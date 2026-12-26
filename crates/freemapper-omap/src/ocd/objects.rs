// SPDX-License-Identifier: AGPL-3.0-or-later

//! The objects of an OCAD file in the map model (format reference section 5), and the reader that
//! joins container, strings, symbols and objects into a [`MapDocument`].
//!
//! Units are the inverse of freemapper's OCAD writer: OCAD stores 0.01 mm with y up, the model
//! 0.001 mm with y down, so x is multiplied by 10 and y by -10. The paper origin stays where it
//! is, which matches the georeferencing of the scale parameter string (`map_ref_mm` = (0, 0)).
//!
//! Known limits of stage 1: the angle of area objects (rotated hatching or patterns) is not read,
//! so such areas print with the pattern at the symbol's own angle; double-line gap flags and
//! virtual area borders are ignored; the map notes string is not read.

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use super::container::{Container, ObjectRecord, bad};
use super::numbers::{SetChoice, choose_set, code_for_number, issprom, number_by_name, school};
use super::strings::read_georef;
use super::symbols::SymbolTable;
use super::{
    OCD_HIDDEN_IGNORED, OCD_MOSTLY_UNMAPPED, OCD_OBJECT_UNSUPPORTED, OCD_OBJECTS_CUT,
    OCD_SHEET_OBJECTS_IGNORED, OCD_SYMBOL_UNMAPPED, OCD_TEMPLATE_IGNORED,
};
use crate::coord::{FLAG_CLOSE, FLAG_CURVE_START, FLAG_DASH, FLAG_HOLE};
use crate::symbol_set::{WALKABLE_AREA_CODE, issprom_enlargement};
use crate::{
    ImportNote, ImportSeverity, MapCoord, MapDocument, MapObject, MapObjectKind, MapPart,
    OmapError, SymbolSet,
};

/// The one scale freemapper writes schoolyard maps at; an ISSprOM file there gets no sprint enlargement.
const SCHOOLYARD_SCALE: u32 = 1000;

/// Most coordinates one object may have. Real objects stay far below; the record length bounds
/// the count first, so this only stops a single absurd object.
pub(crate) const MAX_COORDS_PER_OBJECT: usize = 1 << 20;
/// Most coordinates one file may have in all: the work budget of the reader. The records do not
/// overlap, so the file size bounds the total already; this keeps a huge file from turning into
/// gigabytes of model.
pub(crate) const MAX_COORDS_PER_FILE: usize = 1 << 24;

/// The name of the one part, as OOM names the part of a new map.
const PART_NAME: &str = "default part";
/// Part and tag of freemapper's base area in its `.omap`; page builders know it by the tag
/// (`freemapper_render::build::BASE_TAG`).
const BASE_PART: &str = "base";
const BASE_TAG: (&str, &str) = ("freemapper:source", "base");
/// Thousands of the walkable-area symbol in [`SHEET_SYMBOLS`].
const WALKABLE_AREA: i32 = 990;
/// String type of a background map (reference section 7).
const STRING_TEMPLATE: i32 = 8;
/// How many symbol numbers the refusal names before it says how many more there are.
const MAX_NUMBERS_IN_MESSAGE: usize = 20;

// Object record (reference 5.1): offsets in the 56-byte header.
const OBJECT_HEADER_LEN: usize = 56;
const SYM_AT: usize = 0;
const OTP_AT: usize = 4;
const ANGLE_AT: usize = 6;
const N_ITEM_AT: usize = 44;
const N_TEXT_AT: usize = 48;
const COORD_LEN: usize = 8;
/// `nText` counts units of 8 bytes.
const TEXT_UNIT: usize = 8;
/// Angles are 0.1 degree, counter-clockwise.
const FULL_TURN: i32 = 3600;

// Object types (`Otp`).
const OTP_POINT: u8 = 1;
const OTP_LINE: u8 = 2;
const OTP_AREA: u8 = 3;
const OTP_TEXT: u8 = 4;
const OTP_FORMATTED_TEXT: u8 = 5;

// TDPoly flag bits (reference 5.2).
const X_CURVE_1: u8 = 1;
const X_CURVE_2: u8 = 2;
const Y_CORNER: u8 = 1;
const Y_HOLE: u8 = 2;
const Y_DASH: u8 = 8;

// Symbol record (reference 3.1 and 3.6).
const SYMBOL_STATUS_AT: usize = 11;
/// `Status` value of a hidden symbol, in the low four bits (16 marks a selected symbol).
const SYMBOL_HIDDEN: u8 = 2;
const CS_MODE_AT: usize = 13;
const CS_OBJ_TYPE_AT: usize = 14;
const SYMBOL_LINE: u8 = 2;
const SYMBOL_AREA: u8 = 3;
const SYMBOL_TEXT: u8 = 4;
const SYMBOL_NAME_AT: usize = 56;
const SYMBOL_NAME_UNITS: usize = 63;
const TEXT_ALIGNMENT_AT: usize = 840;
const TEXT_FRAME_AT: usize = 990;

// OOM symbol types of the embedded sets.
const SET_POINT: u32 = 1;
const SET_LINE: u32 = 2;
const SET_AREA: u32 = 4;
const SET_TEXT: u32 = 8;
const SET_COMBINED: u32 = 16;

/// The caps the reader works with; tests lower them.
#[derive(Debug, Clone, Copy)]
struct Limits {
    per_object: usize,
    per_file: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_object: MAX_COORDS_PER_OBJECT,
            per_file: MAX_COORDS_PER_FILE,
        }
    }
}

fn bytes_at<const N: usize>(rec: &[u8], at: usize) -> Option<[u8; N]> {
    rec.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn i32_at(rec: &[u8], at: usize) -> Option<i32> {
    bytes_at(rec, at).map(i32::from_le_bytes)
}

fn i16_at(rec: &[u8], at: usize) -> Option<i16> {
    bytes_at(rec, at).map(i16::from_le_bytes)
}

/// The header fields of an object record, with the coordinates and the text checked to lie
/// inside the record.
#[derive(Debug, Clone, Copy)]
struct Header {
    symbol: i32,
    otp: u8,
    angle: i16,
    n_item: usize,
    text_at: usize,
    text_len: usize,
    /// Whether the text lies inside the record. Purple Pen writes the record length without the
    /// text (reference 1.3), so a text past the record drops that object, not the file.
    text_fits: bool,
}

/// Reads and checks the header. The counts are compared with the record's own length before
/// anything is allocated from them.
fn header(rec: &[u8], limits: Limits) -> Result<Header, OmapError> {
    let cut = || bad("an object record is cut off");
    let symbol = i32_at(rec, SYM_AT).ok_or_else(cut)?;
    let otp = *rec.get(OTP_AT).ok_or_else(cut)?;
    let angle = i16_at(rec, ANGLE_AT).ok_or_else(cut)?;
    let n_item = bytes_at(rec, N_ITEM_AT)
        .map(u32::from_le_bytes)
        .ok_or_else(cut)?;
    let n_text = bytes_at(rec, N_TEXT_AT)
        .map(u16::from_le_bytes)
        .ok_or_else(cut)?;
    let n_item = usize::try_from(n_item).unwrap_or(usize::MAX);
    let text_at = n_item
        .checked_mul(COORD_LEN)
        .and_then(|len| len.checked_add(OBJECT_HEADER_LEN))
        .filter(|&end| end <= rec.len())
        .ok_or_else(|| bad("the coordinates of an object reach past its record"))?;
    if n_item > limits.per_object {
        return Err(bad("an object has too many coordinates"));
    }
    let text_len = usize::from(n_text) * TEXT_UNIT;
    let text_fits = text_at
        .checked_add(text_len)
        .is_some_and(|end| end <= rec.len());
    Ok(Header {
        symbol,
        otp,
        angle,
        n_item,
        text_at,
        text_len: if text_fits { text_len } else { 0 },
        text_fits,
    })
}

/// One coordinate in model units (0.001 mm, y down) with the OCAD flag bits.
#[derive(Debug, Clone, Copy)]
struct Tdpoly {
    x: i32,
    y: i32,
    xflags: u8,
    yflags: u8,
}

impl Tdpoly {
    fn is_control(&self) -> bool {
        self.xflags & (X_CURVE_1 | X_CURVE_2) != 0
    }

    fn same_place(&self, c: &MapCoord) -> bool {
        self.x == c.x && self.y == c.y
    }
}

/// The coordinates of a checked record. The value is the upper 24 bits (arithmetic shift), so
/// at most 2^23 units; times 10 it stays inside `i32`.
fn coords(rec: &[u8], h: &Header) -> Result<Vec<Tdpoly>, OmapError> {
    (0..h.n_item)
        .map(|i| {
            let at = OBJECT_HEADER_LEN + i * COORD_LEN;
            let (x, y) = (i32_at(rec, at)?, i32_at(rec, at + 4)?);
            Some(Tdpoly {
                x: (x >> 8) * 10,
                y: -((y >> 8) * 10),
                xflags: (x & 0xFF) as u8,
                yflags: (y & 0xFF) as u8,
            })
        })
        .collect::<Option<_>>()
        // Not reached: `header` checked the length.
        .ok_or_else(|| bad("an object record is cut off"))
}

/// Model coordinates of one line or ring. Two control points (x flags 1 and 2) between two
/// anchors make a Bézier curve: the anchor before them gets `FLAG_CURVE_START`. Control points
/// that do not form such a run stay as plain points. A corner (y flag 1) or a dash point (y flag
/// 8) on an anchor becomes a dash point.
fn path_coords(raw: &[Tdpoly]) -> Vec<MapCoord> {
    let mut out: Vec<MapCoord> = raw
        .iter()
        .map(|p| MapCoord {
            x: p.x,
            y: p.y,
            flags: if !p.is_control() && p.yflags & (Y_CORNER | Y_DASH) != 0 {
                FLAG_DASH
            } else {
                0
            },
        })
        .collect();
    for j in 1..raw.len().saturating_sub(2) {
        if raw[j].xflags & X_CURVE_1 != 0
            && raw[j + 1].xflags & X_CURVE_2 != 0
            && !raw[j - 1].is_control()
            && !raw[j + 2].is_control()
        {
            out[j - 1].flags |= FLAG_CURVE_START;
        }
    }
    out
}

/// The rings of an area, each closed and ending with the hole flag as OOM expects. A ring starts
/// at the first point or at a point with y flag 2; an open ring gets its first point repeated.
fn area_coords(raw: &[Tdpoly]) -> Vec<MapCoord> {
    let mut out = Vec::with_capacity(raw.len() + 1);
    let mut start = 0;
    while start < raw.len() {
        let end = (start + 1..raw.len())
            .find(|&i| raw[i].yflags & Y_HOLE != 0)
            .unwrap_or(raw.len());
        let ring = &raw[start..end];
        let mut coords = path_coords(ring);
        let first = ring[0];
        let closed = coords.len() > 1 && coords.last().is_some_and(|l| first.same_place(l));
        match coords.last_mut() {
            Some(last) if closed => last.flags |= FLAG_HOLE | FLAG_CLOSE,
            _ => coords.push(MapCoord {
                x: first.x,
                y: first.y,
                flags: FLAG_HOLE | FLAG_CLOSE,
            }),
        }
        out.extend(coords);
        start = end;
    }
    out
}

/// A line; one that ends where it starts is closed, as the writer stores a closed path.
fn line_coords(raw: &[Tdpoly]) -> Vec<MapCoord> {
    let mut coords = path_coords(raw);
    if let (Some(first), true) = (raw.first(), coords.len() >= 3)
        && let Some(last) = coords.last_mut()
        && first.same_place(last)
    {
        last.flags |= FLAG_HOLE | FLAG_CLOSE;
    }
    coords
}

/// The text of a checked record: UTF-16LE up to the first NUL, CR LF as line break. One leading
/// CR LF is dropped: OOM's exporter doubles a leading line break because its importer drops one
/// (reference 5.6), so that is how such a text reads back as written.
fn text_of(rec: &[u8], h: &Header) -> String {
    let bytes = rec.get(h.text_at..h.text_at + h.text_len).unwrap_or(&[]);
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| u16::from_le_bytes(b))
        .take_while(|&u| u != 0);
    let text: String = char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    text.strip_prefix("\r\n")
        .unwrap_or(&text)
        .replace("\r\n", "\n")
}

/// An angle in 0.1 degree, counter-clockwise, as radians in [0, 2π).
fn angle_rad(angle: i16) -> f64 {
    (f64::from(i32::from(angle).rem_euclid(FULL_TURN)) / 10.0).to_radians()
}

/// What the reader needs to know about one symbol of the file.
#[derive(Debug, Clone, Copy, Default)]
struct SymbolInfo {
    /// A symbol of OCAD's course setting (`CsMode` or `CsObjType` set).
    course_setting: bool,
    /// A hidden symbol (`Status` 2, the selected bit 16 aside): OCAD neither shows nor prints its
    /// objects.
    hidden: bool,
    /// Text alignment in the model's terms.
    h_align: u8,
    v_align: u8,
    /// A text symbol with a frame (`FrMode` set).
    framed: bool,
    /// One of freemapper's own sheet symbols (see [`is_sheet_symbol`]).
    sheet: bool,
}

/// OCAD's `Alignment` (bits 0-1 horizontal: left, centre, right, justified; bits 2-3 vertical:
/// bottom, middle, top) as the model's `h_align` (0 left, 1 centre, 2 right) and `v_align`
/// (0 baseline, 1 top, 2 centre). Justified reads as left, bottom as baseline.
fn alignment(a: i16) -> (u8, u8) {
    let h = match a & 3 {
        1 => 1,
        2 => 2,
        _ => 0,
    };
    let v = match (a >> 2) & 3 {
        1 => 2,
        2 => 1,
        _ => 0,
    };
    (h, v)
}

/// The symbols freemapper's writer numbers itself, by thousands: the walkable-area fill (990), the
/// map title, text and small text (991 to 993) and the bar scale line (994), with the object
/// type and the name the writer gives them. The fill is read as the base area, the others are left
/// out. A second alignment or a border takes a number
/// above (993001), which the thousands cover.
const SHEET_SYMBOLS: [(i32, u8, &str); 5] = [
    (WALKABLE_AREA, SYMBOL_AREA, "Walkable area (base fill)"),
    (991, SYMBOL_TEXT, "Map title"),
    (992, SYMBOL_TEXT, "Map text"),
    (993, SYMBOL_TEXT, "Map small text"),
    (994, SYMBOL_LINE, "Bar scale line"),
];

/// Whether a symbol is one of freemapper's sheet symbols: the number, the symbol type and the name
/// must all match, so a club's own symbol numbered 990 to 994 stays an ordinary symbol.
fn is_sheet_symbol(number: i32, otp: u8, name: &str) -> bool {
    SHEET_SYMBOLS
        .iter()
        .any(|&(thousands, t, n)| number / 1000 == thousands && otp == t && name == n)
}

/// The name of a symbol record: UTF-16 at offset 56, at most 63 units, up to the first NUL.
fn symbol_name(rec: &[u8]) -> String {
    let units = rec
        .get(SYMBOL_NAME_AT..)
        .unwrap_or(&[])
        .as_chunks::<2>()
        .0
        .iter()
        .take(SYMBOL_NAME_UNITS)
        .map(|&b| u16::from_le_bytes(b))
        .take_while(|&u| u != 0);
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// The facts of every symbol, by number; the first record of a number wins. Each offset is
/// checked against the record, which [`SymbolTable::read`] guarantees only up to `Otp`.
fn symbol_infos(records: &[&[u8]], table: &SymbolTable) -> HashMap<i32, SymbolInfo> {
    let mut out = HashMap::new();
    for ((rec, &number), &otp) in records.iter().zip(&table.numbers).zip(&table.types) {
        let set = |at: usize| rec.get(at).is_some_and(|&b| b != 0);
        let text = otp == SYMBOL_TEXT;
        let (h_align, v_align) = i16_at(rec, TEXT_ALIGNMENT_AT)
            .filter(|_| text)
            .map_or((0, 0), alignment);
        out.entry(number).or_insert(SymbolInfo {
            course_setting: set(CS_MODE_AT) || set(CS_OBJ_TYPE_AT),
            hidden: rec
                .get(SYMBOL_STATUS_AT)
                .is_some_and(|&s| s & 0x0F == SYMBOL_HIDDEN),
            h_align,
            v_align,
            framed: text && set(TEXT_FRAME_AT),
            sheet: is_sheet_symbol(number, otp, &symbol_name(rec)),
        });
    }
    out
}

/// The OOM type of every top-level symbol of an embedded set, by id. Built once per process:
/// [`crate::SymbolSet::symbol_type`] scans the set's XML on every call.
fn symbol_types(school_set: bool) -> &'static HashMap<u32, u32> {
    static ISSPROM: OnceLock<HashMap<u32, u32>> = OnceLock::new();
    static SCHOOL: OnceLock<HashMap<u32, u32>> = OnceLock::new();
    let (cell, set) = if school_set {
        (&SCHOOL, school())
    } else {
        (&ISSPROM, issprom())
    };
    cell.get_or_init(|| {
        set.codes()
            .filter_map(|(_, id)| Some((id, set.symbol_type(id)?)))
            .collect()
    })
}

/// Whether an object of type `otp` can carry a symbol of the set's type `ty`. OCAD reports a line
/// with an area symbol, or the reverse, as an invalid symbol type, so neither is guessed; a
/// combined symbol fits both, because the writer stores its objects as either.
fn fits(otp: u8, ty: u32) -> bool {
    match otp {
        OTP_POINT => ty == SET_POINT,
        OTP_LINE => matches!(ty, SET_LINE | SET_COMBINED),
        OTP_AREA => matches!(ty, SET_AREA | SET_COMBINED),
        OTP_TEXT | OTP_FORMATTED_TEXT => ty == SET_TEXT,
        _ => false,
    }
}

/// Whether the file has freemapper's walkable-area symbol. The writer puts it into every sprint
/// map, used or not, and never into a school map.
fn has_walkable_area(infos: &HashMap<i32, SymbolInfo>) -> bool {
    infos
        .iter()
        .any(|(&n, i)| i.sheet && n / 1000 == WALKABLE_AREA)
}

/// The numbers freemapper's writer moved because they were taken, with the number each stands for
/// (see [`number_by_name`]). Empty for a file without one of freemapper's sheet symbols, which every
/// map it writes has. The first record of a number wins, as in [`symbol_infos`].
fn moved_numbers(
    records: &[&[u8]],
    table: &SymbolTable,
    infos: &HashMap<i32, SymbolInfo>,
) -> HashMap<i32, i32> {
    if !infos.values().any(|i| i.sheet) {
        return HashMap::new();
    }
    let mut out = HashMap::new();
    for (rec, &number) in records.iter().zip(&table.numbers) {
        out.entry(number)
            .or_insert_with(|| number_by_name(number, &symbol_name(rec)).unwrap_or(number));
    }
    out.retain(|from, to| from != to);
    out
}

/// Whether the object has a symbol of freemapper's sheet (see [`is_sheet_symbol`]).
fn sheet(h: &Header, infos: &HashMap<i32, SymbolInfo>) -> bool {
    infos.get(&h.symbol).is_some_and(|i| i.sheet)
}

/// Whether the reader prints objects of this kind at all.
fn supported(h: &Header, infos: &HashMap<i32, SymbolInfo>) -> bool {
    (OTP_POINT..=OTP_FORMATTED_TEXT).contains(&h.otp)
        && h.symbol > 0
        && !infos.get(&h.symbol).is_some_and(|i| i.course_setting)
}

/// Symbol numbers and the number of objects for one note.
#[derive(Debug, Default)]
struct Tally {
    symbols: BTreeSet<i32>,
    count: usize,
}

impl Tally {
    fn add(&mut self, symbol: i32) {
        self.symbols.insert(symbol);
        self.count += 1;
    }

    fn note(self, code: &'static str) -> Option<ImportNote> {
        (self.count > 0).then(|| ImportNote {
            code,
            severity: ImportSeverity::Warning,
            symbols: self.symbols.into_iter().collect(),
            count: self.count,
        })
    }
}

/// A text object in the model: a single anchor (unformatted text) or a box (formatted text,
/// four corners BL, BR, TR, TL). `None` when the coordinates do not fit the kind.
fn text_object(
    h: &Header,
    raw: &[Tdpoly],
    text: String,
    info: SymbolInfo,
) -> Option<MapObjectKind> {
    let box_size = if h.otp == OTP_FORMATTED_TEXT {
        let [bl, br, _, tl] = raw else {
            return None;
        };
        let dist = |a: &Tdpoly, b: &Tdpoly| {
            (f64::from(b.x) - f64::from(a.x)).hypot(f64::from(b.y) - f64::from(a.y))
        };
        Some((dist(bl, br), dist(bl, tl)))
    } else {
        None
    };
    Some(MapObjectKind::Text {
        text,
        h_align: info.h_align,
        v_align: info.v_align,
        rotation_rad: angle_rad(h.angle),
        box_size,
    })
}

/// The model coordinates of a text: the anchor, or the middle of the box.
fn text_anchor(h: &Header, raw: &[Tdpoly]) -> MapCoord {
    if h.otp == OTP_FORMATTED_TEXT {
        let mean = |f: fn(&Tdpoly) -> i32| {
            let sum: i64 = raw.iter().map(|p| i64::from(f(p))).sum();
            // The mean of four i32 values is an i32.
            (sum as f64 / raw.len() as f64).round() as i32
        };
        MapCoord::new(mean(|p| p.x), mean(|p| p.y))
    } else {
        MapCoord::new(raw[0].x, raw[0].y)
    }
}

/// Reads an OCAD file (format 12 or later) into the map model.
pub(crate) fn read_document(bytes: &[u8]) -> Result<MapDocument, OmapError> {
    read_with(bytes, Limits::default())
}

fn read_with(bytes: &[u8], limits: Limits) -> Result<MapDocument, OmapError> {
    let container = Container::parse(bytes)?;
    let strings = container.strings()?;
    let (georef, _) = read_georef(&strings)?;
    let templates = strings
        .iter()
        .filter(|(k, _)| *k == STRING_TEMPLATE)
        .count();
    let symbol_records = container.symbol_records()?;
    let table = SymbolTable::read(&symbol_records)?;
    let infos = symbol_infos(&symbol_records, &table);
    let moved = moved_numbers(&symbol_records, &table, &infos);
    let number_of = |h: &Header| moved.get(&h.symbol).copied().unwrap_or(h.symbol);
    let records = container.object_records()?;
    let cut = container.object_chain_cut()?;
    let hidden_by = |record: &ObjectRecord, h: &Header| {
        record.is_hidden() || infos.get(&h.symbol).is_some_and(|i| i.hidden)
    };

    // First pass: every header is checked (the container left out deleted entries), and the
    // numbers of the objects that may print choose the set.
    let mut numbers = Vec::new();
    for record in &records {
        let h = header(record.bytes, limits)?;
        if !hidden_by(record, &h) && !sheet(&h, &infos) && supported(&h, &infos) {
            numbers.push(number_of(&h));
        }
    }
    let school_set = choose_set(&numbers) == SetChoice::School;
    let set = if school_set { school() } else { issprom() };
    let types = symbol_types(school_set);
    let mut resolved: HashMap<i32, Option<(u32, u32)>> = HashMap::new();

    let (mut objects, mut base) = (Vec::new(), Vec::new());
    let (mut unmapped, mut unsupported, mut hidden) =
        (Tally::default(), Tally::default(), Tally::default());
    let mut sheet_objects = 0usize;
    let (mut considered, mut budget, mut dropped_late) = (0usize, 0usize, 0usize);
    for record in &records {
        let rec = record.bytes;
        let h = header(rec, limits)?;
        if hidden_by(record, &h) {
            hidden.add(h.symbol);
            continue;
        }
        if sheet(&h, &infos) {
            if h.symbol / 1000 == WALKABLE_AREA && h.otp == OTP_AREA && h.n_item > 0 {
                budget += h.n_item;
                if budget > limits.per_file {
                    return Err(bad("it has too many coordinates"));
                }
                base.push(area_coords(&coords(rec, &h)?));
            } else {
                sheet_objects += 1;
            }
            continue;
        }
        if !supported(&h, &infos) {
            unsupported.add(h.symbol);
            continue;
        }
        considered += 1;
        let symbol = *resolved.entry(h.symbol).or_insert_with(|| {
            let code = code_for_number(number_of(&h), school_set)?;
            let id = set.id_for_code(&code)?;
            Some((id, *types.get(&id)?))
        });
        let Some((symbol_id, _)) = symbol.filter(|&(_, ty)| fits(h.otp, ty)) else {
            unmapped.add(h.symbol);
            continue;
        };
        let text = matches!(h.otp, OTP_TEXT | OTP_FORMATTED_TEXT);
        // From here a drop is not a mapping failure: the object has a symbol but cannot print, so
        // it leaves the share that `ocd_mostly_unmapped` compares.
        if text && !h.text_fits {
            considered -= 1;
            dropped_late += 1;
            unsupported.add(h.symbol);
            continue;
        }
        budget += h.n_item;
        if budget > limits.per_file {
            return Err(bad("it has too many coordinates"));
        }
        let raw = coords(rec, &h)?;
        if raw.is_empty() {
            considered -= 1;
            dropped_late += 1;
            unsupported.add(h.symbol);
            continue;
        }
        let info = infos.get(&h.symbol).copied().unwrap_or_default();
        let (kind, coords) = match h.otp {
            OTP_POINT => (
                MapObjectKind::Point {
                    rotation_rad: angle_rad(h.angle),
                },
                vec![MapCoord::new(raw[0].x, raw[0].y)],
            ),
            OTP_LINE => (MapObjectKind::Path, line_coords(&raw)),
            OTP_AREA => (MapObjectKind::Path, area_coords(&raw)),
            _ => {
                let Some(kind) = text_object(&h, &raw, text_of(rec, &h), info) else {
                    considered -= 1;
                    dropped_late += 1;
                    unsupported.add(h.symbol);
                    continue;
                };
                if h.otp == OTP_FORMATTED_TEXT || info.framed {
                    unsupported.add(h.symbol);
                }
                (kind, vec![text_anchor(&h, &raw)])
            }
        };
        objects.push(MapObject {
            symbol_id,
            kind,
            coords,
            tags: Vec::new(),
            pattern: None,
        });
    }

    let mapped = considered - unmapped.count;
    if objects.is_empty() {
        return Err(nothing_to_print(
            mapped,
            &unmapped.symbols,
            unsupported.count > 0 && considered + dropped_late == 0 && hidden.count == 0,
        ));
    }
    let mut import_notes = Vec::new();
    import_notes.extend(unmapped.note(OCD_SYMBOL_UNMAPPED));
    if mapped * 2 < considered {
        import_notes.push(ImportNote {
            code: OCD_MOSTLY_UNMAPPED,
            severity: ImportSeverity::Warning,
            symbols: Vec::new(),
            count: considered,
        });
    }
    import_notes.extend(unsupported.note(OCD_OBJECT_UNSUPPORTED));
    import_notes.extend(hidden.note(OCD_HIDDEN_IGNORED).map(|n| ImportNote {
        severity: ImportSeverity::Info,
        ..n
    }));
    if sheet_objects > 0 {
        import_notes.push(ImportNote {
            code: OCD_SHEET_OBJECTS_IGNORED,
            severity: ImportSeverity::Info,
            symbols: Vec::new(),
            count: sheet_objects,
        });
    }
    if templates > 0 {
        import_notes.push(ImportNote {
            code: OCD_TEMPLATE_IGNORED,
            severity: ImportSeverity::Info,
            symbols: Vec::new(),
            count: templates,
        });
    }
    if cut {
        import_notes.push(ImportNote {
            code: OCD_OBJECTS_CUT,
            severity: ImportSeverity::Warning,
            symbols: Vec::new(),
            count: records.len(),
        });
    }

    // freemapper writes a sprint map below 1:4000 with the ISSprOM symbols enlarged, as a `.omap` at that
    // scale holds them; the school set has its fixed size. At 1:1000, the schoolyard scale, a school map
    // without a school-only symbol reads as ISSprOM too, so the set keeps its size there unless the
    // file says that it is a sprint map.
    let school_scale = georef.scale_denominator == SCHOOLYARD_SCALE && !has_walkable_area(&infos);
    let mut symbol_set = if school_set || school_scale {
        set.clone()
    } else {
        set.enlarged_issprom(issprom_enlargement(georef.scale_denominator))
    };
    // As in a `.omap`, where the set is the file's own and has the file's scale.
    symbol_set.scale_denominator = georef.scale_denominator;
    let mut parts = vec![MapPart {
        name: PART_NAME.to_owned(),
        objects,
    }];
    if !base.is_empty() {
        symbol_set = symbol_set.with_walkable_area();
        parts.extend(base_part(&symbol_set, base));
    }
    Ok(MapDocument {
        notes: String::new(),
        georef,
        symbol_set,
        parts,
        templates: Vec::new(),
        unknown_objects: 0,
        import_notes,
    })
}

/// freemapper's base area as its `.omap` holds it: a part of its own with the tagged areas.
fn base_part(set: &SymbolSet, areas: Vec<Vec<MapCoord>>) -> Option<MapPart> {
    let symbol_id = set.id_for_code(WALKABLE_AREA_CODE)?;
    let objects = areas
        .into_iter()
        .map(|coords| MapObject {
            symbol_id,
            kind: MapObjectKind::Path,
            coords,
            tags: vec![(BASE_TAG.0.to_owned(), BASE_TAG.1.to_owned())],
            pattern: None,
        })
        .collect();
    Some(MapPart {
        name: BASE_PART.to_owned(),
        objects,
    })
}

/// An OCAD symbol number as OCAD shows it, with three decimals (reference 3.2).
fn number_text(n: i32) -> String {
    format!("{}.{:03}", n / 1000, n % 1000)
}

/// The refusal for a file without a printable object. When objects were considered and none
/// mapped, it names their numbers (`unmapped`, ascending); when every object was of a kind the
/// reader leaves out (`only_unsupported`), it says so; otherwise there is nothing to print.
fn nothing_to_print(mapped: usize, unmapped: &BTreeSet<i32>, only_unsupported: bool) -> OmapError {
    let text = if mapped == 0 && !unmapped.is_empty() {
        let mut list = unmapped
            .iter()
            .take(MAX_NUMBERS_IN_MESSAGE)
            .map(|&n| number_text(n))
            .collect::<Vec<_>>()
            .join(", ");
        if unmapped.len() > MAX_NUMBERS_IN_MESSAGE {
            list.push_str(&format!(
                " and {} more",
                unmapped.len() - MAX_NUMBERS_IN_MESSAGE
            ));
        }
        format!(
            "None of the symbols in this OCAD file ({list}) is in the ISSprOM 2019 or school map \
             2019 set, so save the map as .omap in OpenOrienteering Mapper and print that."
        )
    } else if only_unsupported {
        "The OCAD file holds only graphics, images, line texts or course-setting objects, and this \
         program prints none of these."
            .to_owned()
    } else {
        "The OCAD file has no map objects to print.".to_owned()
    };
    OmapError::Unsupported(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MapGeoref, closed_ring};

    // Hand-built files after the reference: header, string block at 60, symbol block, object
    // block, then the records (sections 1.1 to 1.4, 3.1, 3.6, 5.1, 5.2, 5.6).
    const STR0: usize = 60;
    const SYM0: usize = STR0 + 4 + 256 * 16;
    const OBJ0: usize = SYM0 + 4 + 256 * 4;
    const DATA: usize = OBJ0 + 4 + 256 * 40;
    const GEOREF: &[u8] =
        b"\tm4000\tg25.0000\tr1\tx413500\ty5824200\ta5.37\td100.000000\ti8008\tb0.00\tc0.00";

    fn put(buf: &mut [u8], at: usize, bytes: &[u8]) {
        buf[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn put_u32(buf: &mut [u8], at: usize, v: u32) {
        put(buf, at, &v.to_le_bytes());
    }

    fn align8(b: &mut Vec<u8>) {
        b.resize(b.len().next_multiple_of(8), 0);
    }

    /// The parts of a file; `build` lays them out.
    struct Ocd {
        strings: Vec<(i32, Vec<u8>)>,
        symbols: Vec<Vec<u8>>,
        /// (index status, record)
        objects: Vec<(u8, Vec<u8>)>,
        /// `next` of the object index block.
        object_next: u32,
    }

    impl Ocd {
        fn new() -> Self {
            Self {
                strings: vec![(1039, GEOREF.to_vec())],
                symbols: Vec::new(),
                objects: Vec::new(),
                object_next: 0,
            }
        }

        fn symbol(mut self, rec: Vec<u8>) -> Self {
            self.symbols.push(rec);
            self
        }

        fn object(mut self, rec: Vec<u8>) -> Self {
            self.objects.push((1, rec));
            self
        }

        fn build(&self) -> Vec<u8> {
            let mut b = vec![0u8; DATA];
            put(&mut b, 0, &[0xAD, 0x0C]);
            put(&mut b, 4, &12u16.to_le_bytes());
            put_u32(&mut b, 8, SYM0 as u32);
            put_u32(&mut b, 12, OBJ0 as u32);
            put_u32(&mut b, 32, STR0 as u32);
            for (i, (kind, s)) in self.strings.iter().enumerate() {
                let pos = b.len();
                b.extend_from_slice(s);
                b.push(0);
                align8(&mut b);
                let e = STR0 + 4 + i * 16;
                put_u32(&mut b, e, pos as u32);
                put_u32(&mut b, e + 4, (s.len() + 1) as u32);
                put(&mut b, e + 8, &kind.to_le_bytes());
            }
            for (i, rec) in self.symbols.iter().enumerate() {
                let pos = b.len();
                b.extend_from_slice(rec);
                align8(&mut b);
                put_u32(&mut b, SYM0 + 4 + i * 4, pos as u32);
            }
            put_u32(&mut b, OBJ0, self.object_next);
            for (i, (status, rec)) in self.objects.iter().enumerate() {
                let pos = b.len();
                b.extend_from_slice(rec);
                align8(&mut b);
                let e = OBJ0 + 4 + i * 40;
                put_u32(&mut b, e + 16, pos as u32);
                put_u32(&mut b, e + 20, rec.len() as u32);
                put(&mut b, e + 24, &rec[0..4]);
                b[e + 28] = rec[4];
                b[e + 30] = *status;
            }
            b
        }
    }

    /// A symbol record of the 796-byte base size.
    fn symbol(number: i32, otp: u8) -> Vec<u8> {
        let mut r = vec![0u8; 796];
        put_u32(&mut r, 0, 796);
        put(&mut r, 4, &number.to_le_bytes());
        r[8] = otp;
        r
    }

    /// A text symbol (1036 bytes) with `Alignment` and `FrMode`.
    fn text_symbol(number: i32, alignment: i16, frame: u8) -> Vec<u8> {
        let mut r = vec![0u8; 1036];
        put_u32(&mut r, 0, 1036);
        put(&mut r, 4, &number.to_le_bytes());
        r[8] = 4;
        put(&mut r, 840, &alignment.to_le_bytes());
        r[990] = frame;
        r
    }

    /// One TDPoly coordinate: (x, y) in 0.01 mm with y up, then the x and y flags.
    type Raw = (i32, i32, u8, u8);

    fn c(x: i32, y: i32) -> Raw {
        (x, y, 0, 0)
    }

    /// An object record: header, coordinates, text (UTF-16LE, CR LF, NUL, padded to 64 bytes).
    fn object(sym: i32, otp: u8, angle: i16, coords: &[Raw], text: Option<&str>) -> Vec<u8> {
        let text_bytes = text.map_or_else(Vec::new, |t| {
            let mut v: Vec<u8> = t
                .replace('\n', "\r\n")
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            v.resize(v.len().next_multiple_of(64), 0);
            v
        });
        let mut r = vec![0u8; 56];
        put(&mut r, 0, &sym.to_le_bytes());
        r[4] = otp;
        put(&mut r, 6, &angle.to_le_bytes());
        put_u32(&mut r, 44, coords.len() as u32);
        put(&mut r, 48, &((text_bytes.len() / 8) as u16).to_le_bytes());
        for &(x, y, xf, yf) in coords {
            r.extend_from_slice(&((x << 8) | i32::from(xf)).to_le_bytes());
            r.extend_from_slice(&((y << 8) | i32::from(yf)).to_le_bytes());
        }
        r.extend_from_slice(&text_bytes);
        r
    }

    fn line(sym: i32, coords: &[Raw]) -> Vec<u8> {
        object(sym, 2, 0, coords, None)
    }

    fn point(sym: i32, angle: i16, at: Raw) -> Vec<u8> {
        object(sym, 1, angle, &[at], None)
    }

    /// The expected model coordinate of an OCAD one: 0.001 mm, y down.
    fn mc(x: i32, y: i32, flags: u8) -> MapCoord {
        MapCoord { x, y, flags }
    }

    fn id(code: &str) -> u32 {
        issprom().id_for_code(code).unwrap()
    }

    fn read(b: &[u8]) -> MapDocument {
        read_document(b).unwrap()
    }

    fn objects(doc: &MapDocument) -> Vec<MapObject> {
        doc.parts.iter().flat_map(|p| p.objects.clone()).collect()
    }

    fn message(r: Result<MapDocument, OmapError>) -> String {
        match r {
            Err(OmapError::Unsupported(m)) => m,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    fn note(doc: &MapDocument, code: &str) -> Option<ImportNote> {
        doc.import_notes.iter().find(|n| n.code == code).cloned()
    }

    #[test]
    fn point_line_area_with_hole_read_equal_to_expected() {
        let outer = [
            c(0, 0),
            c(10_000, 0),
            c(10_000, 10_000),
            c(0, 10_000),
            c(0, 0),
        ];
        // An open hole ring: the reader closes it.
        let hole = [(2000, 2000, 0, 2), c(4000, 2000), c(4000, 4000)];
        let area: Vec<Raw> = outer.iter().chain(&hole).copied().collect();
        let b = Ocd::new()
            .object(point(109_000, 450, c(100, 200)))
            .object(line(506_000, &[c(0, 0), c(1000, 0), c(1000, -500)]))
            .object(object(413_000, 3, 0, &area, None))
            .build();
        let doc = read(&b);

        let mut rings = closed_ring(&[(0, 0), (100_000, 0), (100_000, -100_000), (0, -100_000)]);
        rings.extend(closed_ring(&[
            (20_000, -20_000),
            (40_000, -20_000),
            (40_000, -40_000),
        ]));
        let expected = vec![
            MapObject {
                symbol_id: id("109"),
                kind: MapObjectKind::Point {
                    rotation_rad: 45f64.to_radians(),
                },
                coords: vec![mc(1000, -2000, 0)],
                tags: Vec::new(),
                pattern: None,
            },
            MapObject {
                symbol_id: id("506"),
                kind: MapObjectKind::Path,
                coords: vec![mc(0, 0, 0), mc(10_000, 0, 0), mc(10_000, 5000, 0)],
                tags: Vec::new(),
                pattern: None,
            },
            MapObject {
                symbol_id: id("413"),
                kind: MapObjectKind::Path,
                coords: rings,
                tags: Vec::new(),
                pattern: None,
            },
        ];
        assert_eq!(doc.parts.len(), 1);
        assert_eq!(doc.parts[0].name, "default part");
        assert_eq!(doc.parts[0].objects, expected);
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
        assert_eq!(doc.unknown_objects, 0);
        assert!(doc.templates.is_empty());
        assert_eq!(
            doc.georef,
            MapGeoref {
                scale_denominator: 4000,
                grivation_deg: 5.37,
                ref_projected: Some((413_500.0, 5_824_200.0)),
                crs_spec: Some("+init=epsg:25833".into()),
                ..MapGeoref::default()
            }
        );
        let mut set = issprom().clone();
        set.scale_denominator = 4000;
        assert_eq!(doc.symbol_set, set);
    }

    #[test]
    fn closed_line_keeps_its_close() {
        let closed = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let doc = read(&Ocd::new().object(line(506_000, &closed)).build());
        let flags: Vec<u8> = objects(&doc)[0].coords.iter().map(|c| c.flags).collect();
        assert_eq!(flags, [0, 0, 0, FLAG_HOLE | FLAG_CLOSE]);
    }

    #[test]
    fn curve_and_corner_flags_kept() {
        // Anchor, two control points (x flags 1 and 2), an anchor that is a corner (y flag 1),
        // a dash point (y flag 8), an end point.
        let coords = [
            c(0, 0),
            (100, 100, 1, 0),
            (200, 100, 2, 0),
            (300, 0, 0, 1),
            (400, 0, 0, 8),
            c(500, 0),
        ];
        let doc = read(&Ocd::new().object(line(506_000, &coords)).build());
        let flags: Vec<u8> = objects(&doc)[0].coords.iter().map(|c| c.flags).collect();
        assert_eq!(flags, [FLAG_CURVE_START, 0, 0, FLAG_DASH, FLAG_DASH, 0]);

        // A curve in the hole of an area: the curve start is the point before the first control
        // point, inside the hole ring.
        let area = [
            c(0, 0),
            c(10_000, 0),
            c(10_000, 10_000),
            c(0, 0),
            (1000, 1000, 0, 2),
            (2000, 1500, 1, 0),
            (3000, 1500, 2, 0),
            c(4000, 1000),
            c(1000, 1000),
        ];
        let doc = read(
            &Ocd::new()
                .object(object(413_000, 3, 0, &area, None))
                .build(),
        );
        let flags: Vec<u8> = objects(&doc)[0].coords.iter().map(|c| c.flags).collect();
        assert_eq!(
            flags,
            [
                0,
                0,
                0,
                FLAG_HOLE | FLAG_CLOSE,
                FLAG_CURVE_START,
                0,
                0,
                0,
                FLAG_HOLE | FLAG_CLOSE
            ]
        );

        // Control points without an end point, or at the start: no curve, the points stay.
        for coords in [
            vec![c(0, 0), (100, 100, 1, 0), (200, 100, 2, 0)],
            vec![(100, 100, 1, 0), (200, 100, 2, 0), c(300, 0)],
            vec![c(0, 0), (100, 100, 1, 0), c(300, 0), c(400, 0)],
            // Four control points in a row: no anchor after the first pair.
            vec![
                c(0, 0),
                (100, 100, 1, 0),
                (200, 100, 2, 0),
                (300, 100, 1, 0),
                (400, 100, 2, 0),
                c(500, 0),
            ],
        ] {
            let doc = read(&Ocd::new().object(line(506_000, &coords)).build());
            let o = &objects(&doc)[0];
            assert_eq!(o.coords.len(), coords.len());
            assert!(o.coords.iter().all(|c| c.flags == 0), "{coords:?}");
        }
    }

    #[test]
    fn text_rotation_in_tenth_degrees() {
        // Centred, vertical top (bits 2-3 = 8); anchor then the box corners BL, BR, TR, TL.
        let corners = [
            c(-50, 20),
            c(-500, -10),
            c(400, -10),
            c(400, 60),
            c(-500, 60),
        ];
        let b = Ocd::new()
            .symbol(text_symbol(704_000, 1 | 8, 0))
            .object(object(704_000, 4, 1234, &corners, Some("Ab\nc")))
            .build();
        let doc = read(&b);
        assert_eq!(
            objects(&doc),
            vec![MapObject {
                symbol_id: id("704"),
                kind: MapObjectKind::Text {
                    text: "Ab\nc".into(),
                    h_align: 1,
                    v_align: 1,
                    rotation_rad: 123.4f64.to_radians(),
                    box_size: None,
                },
                coords: vec![mc(-500, -200, 0)],
                tags: Vec::new(),
                pattern: None,
            }]
        );
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
    }

    #[test]
    fn odd_angles_are_normalised_not_fatal() {
        for (angle, degrees) in [
            (-1i16, 359.9f64),
            (3600, 0.0),
            (3601, 0.1),
            (i16::MIN, 323.2),
            (i16::MAX, 36.7),
        ] {
            let b = Ocd::new()
                .object(object(704_000, 4, angle, &[c(0, 0)], Some("x")))
                .object(point(109_000, angle, c(0, 0)))
                .build();
            let kept = objects(&read(&b));
            assert_eq!(kept.len(), 2, "{angle}");
            for o in kept {
                let rotation = match o.kind {
                    MapObjectKind::Text { rotation_rad, .. } => rotation_rad,
                    MapObjectKind::Point { rotation_rad } => rotation_rad,
                    MapObjectKind::Path => panic!("no path here"),
                };
                assert!(
                    (rotation - degrees.to_radians()).abs() < 1e-9,
                    "{angle}: {rotation}"
                );
            }
        }
    }

    #[test]
    fn text_alignment_comes_from_the_symbol_and_defaults_to_left_baseline() {
        let b = Ocd::new()
            .symbol(text_symbol(704_000, 2 | 4, 0))
            .object(object(704_000, 4, 0, &[c(0, 0)], Some("r")))
            .build();
        let MapObjectKind::Text {
            h_align, v_align, ..
        } = objects(&read(&b))[0].kind
        else {
            panic!("no text");
        };
        assert_eq!((h_align, v_align), (2, 2));
        // No symbol record, or one too short for the alignment: left, baseline.
        let mut short = text_symbol(704_000, 2, 0);
        short.truncate(841);
        put_u32(&mut short, 0, 841);
        for b in [
            Ocd::new()
                .object(object(704_000, 4, 0, &[c(0, 0)], Some("l")))
                .build(),
            Ocd::new()
                .symbol(short)
                .object(object(704_000, 4, 0, &[c(0, 0)], Some("l")))
                .build(),
        ] {
            let MapObjectKind::Text {
                h_align, v_align, ..
            } = objects(&read(&b))[0].kind
            else {
                panic!("no text");
            };
            assert_eq!((h_align, v_align), (0, 0));
        }
    }

    #[test]
    fn every_alignment_value_decodes_to_the_models_terms() {
        // Bits 0-1 horizontal (left, centre, right, justified), bits 2-3 vertical (bottom, middle,
        // top). Centre and right are what the round trip cannot show, because the writer's
        // follow-on numbers for them do not map back.
        let cases = [
            (0, (0, 0)),
            (1, (1, 0)),
            (2, (2, 0)),
            (3, (0, 0)),
            (4, (0, 2)),
            (5, (1, 2)),
            (6, (2, 2)),
            (8, (0, 1)),
            (9, (1, 1)),
            (10, (2, 1)),
            (12, (0, 0)),
        ];
        for (bits, expected) in cases {
            assert_eq!(alignment(bits), expected, "{bits}");
            let b = Ocd::new()
                .symbol(text_symbol(704_000, bits, 0))
                .object(object(704_000, 4, 0, &[c(0, 0)], Some("t")))
                .build();
            let MapObjectKind::Text {
                h_align, v_align, ..
            } = objects(&read(&b))[0].kind
            else {
                panic!("no text");
            };
            assert_eq!((h_align, v_align), expected, "{bits}");
        }
    }

    #[test]
    fn coordinate_count_overrun_is_error() {
        let mut rec = line(506_000, &[c(0, 0), c(100, 0)]);
        put_u32(&mut rec, 44, 3);
        let m = message(read_document(&Ocd::new().object(rec).build()));
        assert_eq!(
            m,
            "The OCAD file is damaged: the coordinates of an object reach past its record."
        );
    }

    #[test]
    fn text_past_its_record_drops_that_object_with_a_note() {
        // Purple Pen gives `Len` = 56 + 8 nItem (reference 1.3), so its texts lie past the record.
        let mut rec = object(704_000, 4, 0, &[c(0, 0)], Some("x"));
        let n_text = u16::from_le_bytes([rec[48], rec[49]]);
        put(&mut rec, 48, &(n_text + 1).to_le_bytes());
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(rec)
            .build();
        let doc = read(&b);
        assert_eq!(objects(&doc).len(), 1);
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_OBJECT_UNSUPPORTED,
                severity: ImportSeverity::Warning,
                symbols: vec![704_000],
                count: 1,
            }]
        );
        // `nText` of the largest value on a line: the line needs no text and is kept.
        let mut rec = line(506_000, &[c(0, 0), c(100, 0)]);
        put(&mut rec, 48, &u16::MAX.to_le_bytes());
        let doc = read(&Ocd::new().object(rec).build());
        assert_eq!(objects(&doc).len(), 1);
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
    }

    #[test]
    fn count_of_four_billion_is_error_without_allocating() {
        let mut rec = line(506_000, &[c(0, 0), c(100, 0)]);
        put_u32(&mut rec, 44, u32::MAX);
        let m = message(read_document(&Ocd::new().object(rec).build()));
        assert_eq!(
            m,
            "The OCAD file is damaged: the coordinates of an object reach past its record."
        );
    }

    #[test]
    fn caps_on_coordinates_per_object_and_per_file_are_errors() {
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(1, 0), c(2, 0)]))
            .object(line(506_000, &[c(0, 0), c(1, 0), c(2, 0)]))
            .build();
        let limits = |per_object, per_file| Limits {
            per_object,
            per_file,
        };
        assert_eq!(
            message(read_with(&b, limits(2, 100))),
            "The OCAD file is damaged: an object has too many coordinates."
        );
        assert_eq!(
            message(read_with(&b, limits(3, 5))),
            "The OCAD file is damaged: it has too many coordinates."
        );
        assert_eq!(objects(&read_with(&b, limits(3, 6)).unwrap()).len(), 2);
    }

    #[test]
    fn deleted_objects_are_skipped_before_decoding() {
        // Status 0 and 3 with a count that overruns: never decoded, so no error.
        let mut broken = line(999_000, &[c(0, 0)]);
        put_u32(&mut broken, 44, u32::MAX);
        let mut ocd = Ocd::new().object(line(506_000, &[c(0, 0), c(100, 0)]));
        ocd.objects.push((0, broken.clone()));
        ocd.objects.push((3, broken));
        let doc = read(&ocd.build());
        assert_eq!(objects(&doc).len(), 1);
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
    }

    #[test]
    fn unmapped_symbol_drops_object_and_notes_it() {
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(point(109_000, 0, c(5, 5)))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .object(line(777_000, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        let kept: Vec<u32> = objects(&doc).iter().map(|o| o.symbol_id).collect();
        assert_eq!(kept, [id("506"), id("109")]);
        // Two of four mapped is half: no "mostly unmapped".
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_SYMBOL_UNMAPPED,
                severity: ImportSeverity::Warning,
                symbols: vec![777_000, 999_123],
                count: 2,
            }]
        );
    }

    #[test]
    fn symbol_of_another_kind_is_unmapped() {
        // 506 is a line symbol in the set, 109 a point symbol, 413 an area symbol.
        let b = Ocd::new()
            .object(point(506_000, 0, c(0, 0)))
            .object(line(109_000, &[c(0, 0), c(100, 0)]))
            .object(object(506_000, 4, 0, &[c(0, 0)], Some("t")))
            .object(line(413_000, &[c(0, 0), c(100, 0), c(100, 100)]))
            .object(object(
                506_000,
                3,
                0,
                &[c(0, 0), c(100, 0), c(100, 100), c(0, 0)],
                None,
            ))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        assert_eq!(objects(&doc).len(), 3);
        assert_eq!(
            note(&doc, OCD_SYMBOL_UNMAPPED),
            Some(ImportNote {
                code: OCD_SYMBOL_UNMAPPED,
                severity: ImportSeverity::Warning,
                symbols: vec![109_000, 413_000, 506_000],
                count: 5,
            })
        );
        // A combined symbol (301) takes both: the writer stores its objects as either.
        let b = Ocd::new()
            .object(line(301_000, &[c(0, 0), c(100, 0), c(100, 100)]))
            .object(object(
                301_000,
                3,
                0,
                &[c(0, 0), c(100, 0), c(100, 100), c(0, 0)],
                None,
            ))
            .build();
        assert_eq!(objects(&read(&b)).len(), 2);
    }

    #[test]
    fn under_half_mapped_adds_mostly_unmapped() {
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        assert_eq!(objects(&doc).len(), 1);
        assert_eq!(
            doc.import_notes,
            vec![
                ImportNote {
                    code: OCD_SYMBOL_UNMAPPED,
                    severity: ImportSeverity::Warning,
                    symbols: vec![999_123],
                    count: 2,
                },
                ImportNote {
                    code: OCD_MOSTLY_UNMAPPED,
                    severity: ImportSeverity::Warning,
                    symbols: Vec::new(),
                    count: 3,
                },
            ]
        );
    }

    /// A symbol record with the name freemapper's writer puts at offset 56 (UTF-16, 63 units).
    fn named(mut rec: Vec<u8>, name: &str) -> Vec<u8> {
        for (i, unit) in name.encode_utf16().take(63).enumerate() {
            put(&mut rec, 56 + 2 * i, &unit.to_le_bytes());
        }
        rec
    }

    fn sheet_symbols() -> Ocd {
        let mut text = text_symbol(991_000, 0, 0);
        text = named(text, "Map title");
        Ocd::new()
            .symbol(named(symbol(990_000, 3), "Walkable area (base fill)"))
            .symbol(text)
            .symbol(named(symbol(994_000, 2), "Bar scale line"))
            .symbol(named(symbol(994_001, 2), "Bar scale line"))
    }

    /// freemapper writes a schoolyard and a sprint map at 1:1000; only the sprint map has the
    /// walkable-area symbol, whether an object uses it or not.
    #[test]
    fn walkable_area_symbol_marks_a_sprint_map_at_1_1000() {
        let at_1000 = |name: &str| {
            let mut ocd = Ocd::new()
                .symbol(named(symbol(990_000, 3), name))
                .object(line(506_000, &[c(0, 0), c(100, 0)]));
            ocd.strings = vec![(1039, b"\tm1000".to_vec())];
            read(&ocd.build()).symbol_set
        };
        let mut plain = issprom().clone();
        plain.scale_denominator = 1000;
        let mut enlarged = issprom().enlarged_issprom(4.0);
        enlarged.scale_denominator = 1000;
        assert_eq!(at_1000("Walkable area (base fill)"), enlarged);
        // A club's own symbol 990 says nothing about the map.
        assert_eq!(at_1000("Club area"), plain);
    }

    #[test]
    fn freemappers_sheet_objects_are_ignored_with_one_info_note() {
        let b = sheet_symbols()
            .object(object(991_000, 4, 0, &[c(0, 0)], Some("Title")))
            .object(line(994_000, &[c(0, 0), c(100, 0)]))
            .object(line(994_001, &[c(0, 0), c(100, 0)]))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        assert_eq!(objects(&doc).len(), 1);
        // No unmapped warning and no "mostly unmapped", although 3 of 4 objects are left out.
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_SHEET_OBJECTS_IGNORED,
                severity: ImportSeverity::Info,
                symbols: Vec::new(),
                count: 3,
            }]
        );
        // No walkable area is used, so the set stays the plain one.
        assert_eq!(doc.symbol_set.id_for_code("990"), None);
        assert_eq!(doc.parts.len(), 1);
    }

    /// The walkable area comes back as the base area of the `.omap`: symbol 990 on its own colour
    /// behind all others, in the part `base`, with the tag the page builder knows it by.
    #[test]
    fn the_walkable_area_is_read_as_the_base_area() {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let b = sheet_symbols()
            .object(object(990_000, 3, 0, &square, None))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
        assert_eq!(doc.parts.len(), 2);
        assert_eq!(doc.parts[0].name, "default part");
        let base = &doc.parts[1];
        assert_eq!(base.name, "base");
        assert_eq!(
            base.objects,
            [MapObject {
                symbol_id: doc.symbol_set.id_for_code("990").unwrap(),
                kind: MapObjectKind::Path,
                coords: closed_ring(&[(0, 0), (1000, 0), (1000, -1000)]),
                tags: vec![("freemapper:source".into(), "base".into())],
                pattern: None,
            }]
        );
        assert!(
            doc.symbol_set
                .colors_xml
                .contains(r#"<color priority="32" name="Lower brown 30% for walkable area""#)
        );
        assert!(doc.symbol_set.symbols_xml.contains(r#"inner_color="32""#));
        // The ids of the set stay, so the other objects keep their symbols.
        assert_eq!(doc.parts[0].objects[0].symbol_id, id("506"));
    }

    #[test]
    fn a_file_with_only_the_walkable_area_has_nothing_to_print() {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let b = sheet_symbols()
            .object(object(990_000, 3, 0, &square, None))
            .build();
        assert!(message(read_document(&b)).contains("no map objects"));
    }

    #[test]
    fn the_walkable_area_counts_for_the_coordinate_budget() {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let b = sheet_symbols()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(object(990_000, 3, 0, &square, None))
            .build();
        let with = |per_file| {
            read_with(
                &b,
                Limits {
                    per_file,
                    ..Limits::default()
                },
            )
        };
        assert!(with(6).is_ok());
        assert!(message(with(5)).contains("too many coordinates"));
    }

    /// The symbols as freemapper writes them for a sprint map with the whole set: the outlines of
    /// 301 and 501 take the numbers of 301.1 and 501.5, which move on with 301.6 (freemapper-print
    /// issue 46).
    fn shifted_symbols() -> Ocd {
        [
            (301_001, 2, "Uncrossable body of water (full colour) border"),
            (301_000, 3, "Uncrossable body of water (full colour)"),
            (301_002, 3, "Uncrossable body of water (full colour), fill"),
            (301_003, 2, "Uncrossable body of water, bank line"),
            (501_001, 2, "Paved area, light traffic, with border border"),
            (501_000, 3, "Paved area, light traffic, with border"),
            (501_002, 3, "Paved area, light traffic"),
        ]
        .into_iter()
        .fold(Ocd::new(), |ocd, (n, otp, name)| {
            ocd.symbol(named(symbol(n, otp), name))
        })
    }

    fn shifted_objects(ocd: Ocd) -> Ocd {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        ocd.object(object(301_002, 3, 0, &square, None))
            .object(line(301_003, &[c(0, 0), c(100, 0)]))
            .object(object(501_002, 3, 0, &square, None))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
    }

    #[test]
    fn freemappers_moved_numbers_are_found_by_name() {
        let doc = read(
            &shifted_objects(shifted_symbols().symbol(named(symbol(994_000, 2), "Bar scale line")))
                .build(),
        );
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
        let ids: Vec<u32> = objects(&doc).iter().map(|o| o.symbol_id).collect();
        assert_eq!(ids, [id("301.1"), id("301.6"), id("501.5"), id("506")]);
    }

    /// Without one of freemapper's own symbols the file is somebody else's: OCAD gives a duplicated
    /// symbol the next free number under the same name, and such a symbol stays unmapped.
    #[test]
    fn another_programs_numbers_are_not_matched_by_name() {
        let doc = read(&shifted_objects(shifted_symbols()).build());
        let ids: Vec<u32> = objects(&doc).iter().map(|o| o.symbol_id).collect();
        assert_eq!(ids, [id("506")]);
        assert_eq!(
            note(&doc, OCD_SYMBOL_UNMAPPED).unwrap().symbols,
            [301_002, 301_003, 501_002]
        );
    }

    /// A forest file of freemapper has sheet symbols too, but its ISOM names stand for other symbols in
    /// ISSprOM: 307.1 is a plain fill there and 307 has an outline. Its numbers read as before.
    #[test]
    fn a_forest_file_is_read_by_number() {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let doc = read(
            &Ocd::new()
                .symbol(named(symbol(991_000, 4), "Map title"))
                .symbol(named(symbol(307_100, 3), "Uncrossable marsh"))
                .symbol(named(
                    symbol(301_100, 3),
                    "Uncrossable body of water (full colour)",
                ))
                .object(object(307_100, 3, 0, &square, None))
                .object(object(301_100, 3, 0, &square, None))
                .build(),
        );
        assert_eq!(objects(&doc)[0].symbol_id, id("307.1"));
        assert_eq!(note(&doc, OCD_SYMBOL_UNMAPPED).unwrap().symbols, [301_100]);
    }

    #[test]
    fn a_hidden_walkable_area_stays_hidden() {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let mut hidden = named(symbol(990_000, 3), "Walkable area (base fill)");
        hidden[SYMBOL_STATUS_AT] = SYMBOL_HIDDEN;
        let doc = read(
            &Ocd::new()
                .symbol(hidden)
                .object(object(990_000, 3, 0, &square, None))
                .object(line(506_000, &[c(0, 0), c(100, 0)]))
                .build(),
        );
        assert_eq!(doc.parts.len(), 1);
        assert_eq!(note(&doc, OCD_HIDDEN_IGNORED).unwrap().count, 1);
    }

    /// Only an area with coordinates is a walkable area; anything else with a sheet symbol is left out.
    #[test]
    fn odd_objects_with_sheet_symbols_are_left_out() {
        let square = [c(0, 0), c(100, 0), c(100, 100), c(0, 0)];
        let b = sheet_symbols()
            .object(line(990_000, &[c(0, 0), c(100, 0)]))
            .object(object(990_000, 3, 0, &[], None))
            .object(object(994_000, 3, 0, &square, None))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        assert_eq!(doc.parts.len(), 1);
        assert_eq!(note(&doc, OCD_SHEET_OBJECTS_IGNORED).unwrap().count, 3);
    }

    #[test]
    fn hidden_objects_do_not_choose_the_set() {
        let mut hidden = symbol(542_000, 1);
        hidden[SYMBOL_STATUS_AT] = SYMBOL_HIDDEN;
        let b = Ocd::new()
            .symbol(hidden)
            .object(point(542_000, 0, c(0, 0)))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .build();
        assert_eq!(read(&b).symbol_set.id_for_code("542"), None);
    }

    /// A moved number counts for the choice of the set under the number it stands for.
    #[test]
    fn a_moved_school_symbol_chooses_the_school_set() {
        let doc = read(
            &Ocd::new()
                .symbol(named(symbol(991_000, 4), "Map title"))
                .symbol(named(symbol(544_001, 1), "Pole, small pylon"))
                .object(point(544_001, 0, c(0, 0)))
                .build(),
        );
        assert_eq!(
            objects(&doc)[0].symbol_id,
            school().id_for_code("544").unwrap()
        );
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
    }

    #[test]
    fn a_club_symbol_with_a_sheet_number_stays_unmapped() {
        // Same number, another name; right name, wrong object type; right name, another number.
        let b = Ocd::new()
            .symbol(named(symbol(990_000, 3), "Club area"))
            .symbol(named(symbol(994_000, 3), "Bar scale line"))
            .symbol(named(symbol(995_000, 2), "Bar scale line"))
            .object(object(990_000, 3, 0, &[c(0, 0), c(9, 0), c(9, 9)], None))
            .object(object(994_000, 3, 0, &[c(0, 0), c(9, 0), c(9, 9)], None))
            .object(line(995_000, &[c(0, 0), c(100, 0)]))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        assert!(note(&doc, OCD_SHEET_OBJECTS_IGNORED).is_none());
        assert_eq!(
            note(&doc, OCD_SYMBOL_UNMAPPED).unwrap().symbols,
            [990_000, 994_000, 995_000]
        );
    }

    #[test]
    fn a_file_of_sheet_objects_only_is_refused_as_empty() {
        let b = sheet_symbols()
            .object(line(994_000, &[c(0, 0), c(100, 0)]))
            .object(object(991_000, 4, 0, &[c(0, 0)], Some("Title")))
            .build();
        assert_eq!(
            message(read_document(&b)),
            "The OCAD file has no map objects to print."
        );
    }

    #[test]
    fn objects_that_map_but_do_not_print_are_not_counted_as_mapped() {
        // One real line, one text without coordinates and one unmapped line: of the two
        // candidates that can print only the line maps, which is half, so no "mostly unmapped";
        // and with the empty text counted as mapped the share would hide a third unmapped one.
        let no_coords = object(506_000, 2, 0, &[], None);
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(no_coords.clone())
            .object(no_coords.clone())
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        // Considered: the line and the unmapped line; mapped 1 of 2.
        assert!(note(&doc, OCD_MOSTLY_UNMAPPED).is_none());
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(no_coords.clone())
            .object(no_coords.clone())
            .object(no_coords)
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .build();
        let doc = read(&b);
        // Considered 3 (1 mapped, 2 unmapped): under half. The three empty objects, counted as
        // mapped, would have made it 4 of 6 and silenced the warning.
        assert_eq!(note(&doc, OCD_MOSTLY_UNMAPPED).unwrap().count, 3);
        // The same for texts whose characters lie past their record (Purple Pen files).
        let mut cut = object(704_000, 4, 0, &[c(0, 0)], Some("x"));
        let n_text = u16::from_le_bytes([cut[48], cut[49]]);
        put(&mut cut, 48, &(n_text + 1).to_le_bytes());
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(cut.clone())
            .object(cut)
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .build();
        assert_eq!(note(&read(&b), OCD_MOSTLY_UNMAPPED).unwrap().count, 3);
    }

    #[test]
    fn nothing_mapped_is_refused_naming_numbers() {
        let b = Ocd::new()
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .object(line(888_000, &[c(0, 0), c(100, 0)]))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .object(object(-2, 2, 0, &[c(0, 0), c(1, 1)], None))
            .build();
        assert_eq!(
            message(read_document(&b)),
            "None of the symbols in this OCAD file (888.000, 999.123) is in the ISSprOM 2019 or \
             school map 2019 set, so save the map as .omap in OpenOrienteering Mapper and print that."
        );
        // Course-setting objects are not named as unknown: their numbers are in the set.
        let mut course = symbol(702_000, 1);
        course[13] = 1;
        let b = Ocd::new()
            .symbol(course.clone())
            .object(point(702_000, 0, c(0, 0)))
            .object(line(999_123, &[c(0, 0), c(100, 0)]))
            .build();
        assert!(
            message(read_document(&b)).contains("(999.123) is in"),
            "{:?}",
            read_document(&b)
        );
        // Only objects the program does not print.
        let b = Ocd::new()
            .symbol(course)
            .object(point(702_000, 0, c(0, 0)))
            .object(object(-2, 2, 0, &[c(0, 0), c(1, 1)], None))
            .build();
        assert_eq!(
            message(read_document(&b)),
            "The OCAD file holds only graphics, images, line texts or course-setting objects, \
             and this program prints none of these."
        );
        // A long list is cut after 20 numbers.
        let mut ocd = Ocd::new();
        for i in 0..25 {
            ocd = ocd.object(line(900_001 + i, &[c(0, 0), c(100, 0)]));
        }
        let m = message(read_document(&ocd.build()));
        assert!(m.contains("900.020 and 5 more) is in"), "{m}");
        assert!(!m.contains("900.021"), "{m}");
        // Objects that map but have no coordinates: nothing to print, no numbers to name.
        let b = Ocd::new().object(object(109_000, 1, 0, &[], None)).build();
        assert_eq!(
            message(read_document(&b)),
            "The OCAD file has no map objects to print."
        );
        // No objects at all.
        assert_eq!(
            message(read_document(&Ocd::new().build())),
            "The OCAD file has no map objects to print."
        );
    }

    #[test]
    fn hidden_objects_and_objects_of_hidden_symbols_are_left_out_with_a_note() {
        // Symbol status (offset 11): 2 hidden, 2 | 16 hidden and selected, 1 protected.
        let status = |number: i32, otp: u8, status: u8| {
            let mut r = symbol(number, otp);
            r[11] = status;
            r
        };
        let mut ocd = Ocd::new()
            .symbol(status(413_000, 3, 2))
            .symbol(status(109_000, 1, 2 | 16))
            .symbol(status(201_000, 2, 1))
            .object(line(201_000, &[c(0, 0), c(100, 0)]))
            .object(object(
                413_000,
                3,
                0,
                &[c(0, 0), c(100, 0), c(100, 100)],
                None,
            ))
            .object(point(109_000, 0, c(0, 0)))
            .object(line(506_000, &[c(0, 0), c(100, 0)]));
        // Index status 2: a hidden object.
        ocd.objects.push((2, line(506_000, &[c(0, 0), c(100, 0)])));
        ocd.objects.push((2, point(110_000, 0, c(0, 0))));
        let doc = read(&ocd.build());
        let kept: Vec<u32> = objects(&doc).iter().map(|o| o.symbol_id).collect();
        assert_eq!(kept, [id("201"), id("506")]);
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_HIDDEN_IGNORED,
                severity: ImportSeverity::Info,
                symbols: vec![109_000, 110_000, 413_000, 506_000],
                count: 4,
            }]
        );
    }

    #[test]
    fn one_leading_line_break_is_stripped_from_texts() {
        for (text, expected) in [("\nAb", "Ab"), ("\n\nAb", "\nAb"), ("A\nb", "A\nb")] {
            let b = Ocd::new()
                .object(object(704_000, 4, 0, &[c(0, 0)], Some(text)))
                .build();
            let MapObjectKind::Text {
                text: read_text, ..
            } = &objects(&read(&b))[0].kind
            else {
                panic!("no text");
            };
            assert_eq!(read_text, expected, "{text:?}");
        }
    }

    #[test]
    fn template_string_gives_info_note() {
        let mut ocd = Ocd::new().object(line(506_000, &[c(0, 0), c(100, 0)]));
        ocd.strings.push((
            8,
            b"ortho.jpg\ts1\tr1\tu0.05\tv0.05\tx0\ty0\ta0\tb0\td0".to_vec(),
        ));
        ocd.strings.push((8, b"relief.png\ts0".to_vec()));
        let doc = read(&ocd.build());
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_TEMPLATE_IGNORED,
                severity: ImportSeverity::Info,
                symbols: Vec::new(),
                count: 2,
            }]
        );
        assert!(doc.templates.is_empty());
    }

    #[test]
    fn unsupported_objects_are_noted_and_framed_texts_still_read() {
        let mut course = symbol(702_000, 1);
        course[13] = 1;
        let b = Ocd::new()
            .symbol(course)
            .symbol(text_symbol(704_000, 0, 3))
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            // A graphic object, an image, a line text, a rectangle.
            .object(object(-2, 2, 0, &[c(0, 0), c(1, 1)], None))
            .object(object(-3, 3, 0, &[c(0, 0), c(1, 1), c(1, 0)], None))
            .object(object(506_000, 6, 0, &[c(0, 0), c(1, 1)], Some("along")))
            .object(object(506_000, 7, 0, &[c(0, 0), c(1, 1)], None))
            // An object of OCAD's course setting.
            .object(point(702_000, 0, c(0, 0)))
            // A framed text: read as plain text.
            .object(object(704_000, 4, 0, &[c(10, 20)], Some("framed")))
            .build();
        let doc = read(&b);
        let kept = objects(&doc);
        assert_eq!(kept.len(), 2);
        assert!(matches!(
            &kept[1].kind,
            MapObjectKind::Text { text, box_size: None, .. } if text == "framed"
        ));
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_OBJECT_UNSUPPORTED,
                severity: ImportSeverity::Warning,
                symbols: vec![-3, -2, 506_000, 702_000, 704_000],
                count: 6,
            }]
        );
    }

    #[test]
    fn formatted_text_is_read_as_box_text_with_a_note() {
        // Box corners BL, BR, TR, TL of a 40 x 20 mm box rotated by 90 degrees about (0, 0).
        let corners = [c(0, 0), c(0, 4000), c(-2000, 4000), c(-2000, 0)];
        let b = Ocd::new()
            .object(object(704_000, 5, 900, &corners, Some("box")))
            .build();
        let doc = read(&b);
        let o = &objects(&doc)[0];
        assert_eq!(o.coords, [mc(-10_000, -20_000, 0)]);
        let MapObjectKind::Text {
            box_size,
            rotation_rad,
            ..
        } = &o.kind
        else {
            panic!("no text");
        };
        assert_eq!(*box_size, Some((40_000.0, 20_000.0)));
        assert!((rotation_rad - 90f64.to_radians()).abs() < 1e-12);
        assert_eq!(note(&doc, OCD_OBJECT_UNSUPPORTED).unwrap().count, 1);
        // Not four corners: left out with the note.
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(object(704_000, 5, 0, &[c(0, 0)], Some("box")))
            .build();
        let doc = read(&b);
        assert_eq!(objects(&doc).len(), 1);
        assert_eq!(note(&doc, OCD_OBJECT_UNSUPPORTED).unwrap().count, 1);
    }

    #[test]
    fn objects_without_coordinates_are_left_out_with_a_note() {
        let b = Ocd::new()
            .object(line(506_000, &[c(0, 0), c(100, 0)]))
            .object(object(109_000, 1, 0, &[], None))
            .object(object(704_000, 4, 0, &[], Some("x")))
            .object(object(506_000, 2, 0, &[], None))
            .build();
        let doc = read(&b);
        assert_eq!(objects(&doc).len(), 1);
        assert_eq!(
            note(&doc, OCD_OBJECT_UNSUPPORTED),
            Some(ImportNote {
                code: OCD_OBJECT_UNSUPPORTED,
                severity: ImportSeverity::Warning,
                symbols: vec![109_000, 506_000, 704_000],
                count: 3,
            })
        );
    }

    #[test]
    fn school_numbers_choose_the_school_set_at_the_file_scale() {
        let mut ocd = Ocd::new()
            .object(line(410_002, &[c(0, 0), c(100, 0)]))
            .object(point(542_000, 0, c(0, 0)));
        ocd.strings = vec![(1039, b"\tm1000".to_vec())];
        let doc = read(&ocd.build());
        assert_eq!(doc.symbol_set, *school());
        let codes: Vec<&str> = objects(&doc)
            .iter()
            .map(|o| doc.symbol_set.code_of(o.symbol_id).unwrap())
            .collect();
        assert_eq!(codes, ["410.1", "542"]);
        assert!(doc.import_notes.is_empty(), "{:?}", doc.import_notes);
    }

    #[test]
    fn symbol_set_takes_the_file_scale() {
        let mut ocd = Ocd::new().object(line(506_000, &[c(0, 0), c(100, 0)]));
        ocd.strings = vec![(1039, b"\tm3000".to_vec())];
        let doc = read(&ocd.build());
        assert_eq!(doc.georef.scale_denominator, 3000);
        assert_eq!(doc.symbol_set.scale_denominator, 3000);
        assert_eq!(doc.symbol_set.name, issprom().name);
    }

    /// The `name` attribute of the first line symbol after `code="{code}"` in `xml`.
    fn line_attr(xml: &str, code: &str, name: &str) -> u32 {
        let from = xml.find(&format!(r#" code="{code}""#)).unwrap();
        let needle = format!(r#" {name}=""#);
        let start = from + xml[from..].find(&needle).unwrap() + needle.len();
        let end = start + xml[start..].find('"').unwrap();
        xml[start..end].parse().unwrap()
    }

    #[test]
    fn issprom_symbols_are_enlarged_as_freemapper_wrote_them() {
        // freemapper writes a sprint map below 1:4000 with the symbols enlarged by 4000 / scale (at
        // most 4), as ISSprOM 2019-2 §3.1 sets it for 1:3000; the reader takes them back at that size.
        // 506 is 0.27 mm wide with 1.5 mm dashes at 1:4000.
        for (scale, width, dash) in [
            (3000, 360, 2000),
            (2000, 540, 3000),
            (1001, 1079, 5994),
            (999, 1080, 6000),
            (500, 1080, 6000),
            (4000, 270, 1500),
            (5000, 270, 1500),
        ] {
            let mut ocd = Ocd::new().object(line(506_000, &[c(0, 0), c(100, 0)]));
            ocd.strings = vec![(1039, format!("\tm{scale}").into_bytes())];
            let doc = read(&ocd.build());
            let xml = &doc.symbol_set.symbols_xml;
            assert_eq!(line_attr(xml, "506", "line_width"), width, "1:{scale}");
            assert_eq!(line_attr(xml, "506", "dash_length"), dash, "1:{scale}");
            assert_eq!(doc.symbol_set.scale_denominator, scale);
        }
    }

    #[test]
    fn issprom_at_the_schoolyard_scale_is_the_embedded_set() {
        // 1:1000 is the scale freemapper writes a schoolyard map at, with the school set at its own size. A
        // schoolyard map without a school-only symbol reads as ISSprOM, so the reader cannot tell it from a
        // sprint map at 1:1000 and keeps the symbols at the size of the set, as before free map scales.
        let mut ocd = Ocd::new().object(line(506_000, &[c(0, 0), c(100, 0)]));
        ocd.strings = vec![(1039, b"\tm1000".to_vec())];
        let doc = read(&ocd.build());
        let mut set = issprom().clone();
        set.scale_denominator = 1000;
        assert_eq!(doc.symbol_set, set);
    }

    #[test]
    fn issprom_at_the_base_scale_and_above_is_the_embedded_set() {
        for scale in [4000, 5000, 8000] {
            let mut ocd = Ocd::new().object(line(506_000, &[c(0, 0), c(100, 0)]));
            ocd.strings = vec![(1039, format!("\tm{scale}").into_bytes())];
            let doc = read(&ocd.build());
            let mut set = issprom().clone();
            set.scale_denominator = scale;
            assert_eq!(doc.symbol_set, set, "1:{scale}");
        }
    }

    #[test]
    fn cut_object_index_gives_a_note() {
        let mut ocd = Ocd::new();
        for _ in 0..256 {
            ocd = ocd.object(point(109_000, 0, c(0, 0)));
        }
        ocd.object_next = 900_000_000;
        let doc = read(&ocd.build());
        assert_eq!(objects(&doc).len(), 256);
        assert_eq!(
            doc.import_notes,
            vec![ImportNote {
                code: OCD_OBJECTS_CUT,
                severity: ImportSeverity::Warning,
                symbols: Vec::new(),
                count: 256,
            }]
        );
        // OCAD's garbage link after a block that is not full is a normal end.
        ocd.objects.pop();
        assert!(read(&ocd.build()).import_notes.is_empty());
    }

    #[test]
    fn truncated_files_never_panic() {
        let b = Ocd::new()
            .symbol(text_symbol(704_000, 1, 0))
            .object(point(109_000, 10, c(1, 2)))
            .object(line(
                506_000,
                &[c(0, 0), (1, 1, 1, 0), (2, 1, 2, 0), c(3, 0)],
            ))
            .object(object(704_000, 4, 5, &[c(0, 0)], Some("text")))
            .build();
        assert!(read_document(&b).is_ok());
        for len in 0..b.len() {
            let _ = read_document(&b[..len]);
        }
        // Every byte of the object records, of the symbol header and of the text symbol's
        // alignment and frame flipped in turn: an error or a document, never a panic.
        let at = |entry: usize| u32::from_le_bytes(b[entry..entry + 4].try_into().unwrap());
        let symbol = at(SYM0 + 4) as usize;
        let first_object = at(OBJ0 + 4 + 16) as usize;
        let flips = (symbol..symbol + 16)
            .chain(symbol + 840..symbol + 842)
            .chain([symbol + 990])
            .chain(first_object..b.len());
        for at in flips {
            let mut d = b.clone();
            d[at] ^= 0xFF;
            let _ = read_document(&d);
        }
    }
}
