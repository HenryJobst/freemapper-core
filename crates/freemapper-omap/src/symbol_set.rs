// SPDX-License-Identifier: AGPL-3.0-or-later

//! Symbol sets: colours and symbols copied verbatim from OOM symbol set files.

// Copied from freemapper 743ce4b (freemapper-print ADR 0014); moved here from freemapper-print 918cec2
// (ADR 0012).

use std::collections::BTreeSet;

use super::enlarge::enlarge_symbols;
use super::{MAX_XML_DEPTH, OmapError, too_deep};

/// Symbol number of a norm, e.g. "521" or "501.5".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolCode(pub String);

/// Colours, symbols and grid of a symbol set as raw OOM XML fragments plus a code → id table.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolSet {
    /// Value of `<symbols id="…">`, e.g. "ISSprOM 2019".
    pub name: String,
    pub scale_denominator: u32,
    pub colors_xml: String,
    pub symbols_xml: String,
    pub grid_xml: String,
    /// `<map version="…">` of the file (9 when absent): some symbol defaults depend on it, e.g.
    /// text symbols are rotatable by default before version 9 [TS `loadImpl`].
    pub version: u32,
    codes: Vec<(SymbolCode, u32)>,
    hidden: BTreeSet<u32>,
}

const SCHOOL_2019_ADDITIONS: &str = include_str!("../assets/symbol-sets/school-2019-additions.xml");
const SHEET_ADDITIONS: &str = include_str!("../assets/symbol-sets/sheet-additions.xml");
/// IOF school symbol set 2019: all ISSprOM 2019 symbols are enlarged to 125 %.
pub const SCHOOL_SYMBOL_ENLARGEMENT: f64 = 1.25;

/// The scale (denominator) ISSprOM 2019 draws its symbols for.
const ISSPROM_BASE_SCALE: u32 = 4000;
/// The largest factor [`issprom_enlargement`] returns; `freemapper_contract::MAX_SYMBOL_ENLARGEMENT`.
const MAX_ISSPROM_ENLARGEMENT: f64 = 4.0;

/// The factor ISSprOM 2019 symbols are enlarged by on a sprint map drawn at 1:`scale`: 4000 / `scale`,
/// at least 1.0 and at most 4.0 (4/3 for 1:3000, as ISSprOM 2019-2 §3.1 sets it).
///
/// It is the sprint formula of `freemapper_contract::MapKind::symbol_enlargement`, by which freemapper
/// writes its sprint maps. This crate lies below the contract crate (ADR 0042) and cannot call it; a test
/// of the contract crate keeps the two equal.
pub fn issprom_enlargement(scale: u32) -> f64 {
    if scale == 0 {
        return 1.0;
    }
    (f64::from(ISSPROM_BASE_SCALE) / f64::from(scale)).clamp(1.0, MAX_ISSPROM_ENLARGEMENT)
}

/// The OOM file format version freemapper-print is written against, assumed when a file does not
/// say.
pub const CURRENT_VERSION: u32 = 9;

/// freemapper's walkable area (belaufbare Fläche), the base area under a sprint map: symbol and colour
/// as its `SymbolSet::with_walkable_area` appends them (freemapper ADR 0069). The colour is the mix of
/// "Lower brown 30%" at a priority behind every other one, so it is painted first.
pub(crate) const WALKABLE_AREA_CODE: &str = "990";
const WALKABLE_AREA_SYMBOL: &str = r#"<symbol type="4" id="@" code="990" name="Walkable area (base fill)"><area_symbol inner_color="{priority}" min_area="0" patterns="0"/></symbol>"#;
const WALKABLE_AREA_COLOUR: &str = r#"<color priority="{priority}" name="Lower brown 30% for walkable area" c="0.06" m="0.23" y="0.33" k="0" opacity="1"><spotcolors knockout="true"><component factor="0.3" spotcolor="8"/></spotcolors><cmyk method="custom"/><rgb method="cmyk" r="0.94" g="0.77" b="0.67"/></color>"#;

const ISSPROM_2019_4000: &str = include_str!("../assets/symbol-sets/ISSprOM 2019_4000.omap");

impl SymbolSet {
    /// Extracts colours, symbols, grid and the code → id table from an OOM map file.
    pub fn from_omap_xml(xml: &str) -> Result<Self, OmapError> {
        use quick_xml::Reader;
        use quick_xml::events::Event;

        let mut reader = Reader::from_str(xml);
        let mut stack: Vec<String> = Vec::new();
        let mut scale_denominator = None;
        let mut version = None;
        let mut name = None;
        let (mut colors, mut symbols, mut grid) = (None, None, None);
        let (mut colors_start, mut symbols_start) = (0, 0);
        let mut codes = Vec::new();
        let mut hidden = BTreeSet::new();

        loop {
            let before = position(&reader);
            let event = reader
                .read_event()
                .map_err(|e| OmapError::Xml(e.to_string()))?;
            let after = position(&reader);
            let (e, is_start) = match event {
                Event::Start(e) => (e, true),
                Event::Empty(e) => (e, false),
                Event::End(e) => {
                    match e.name().as_ref() {
                        "colors" => colors = Some(xml[colors_start..after].to_string()),
                        "symbols" => symbols = Some(xml[symbols_start..after].to_string()),
                        _ => {}
                    }
                    stack.pop();
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            let tag = e.name().as_ref().to_string();
            let parent = stack.last().map(String::as_str);
            match (tag.as_str(), parent) {
                ("map", None) => {
                    version = attribute(&e, "version")?.and_then(|v| v.trim().parse().ok());
                }
                ("georeferencing", _) => {
                    scale_denominator = attribute(&e, "scale")?.and_then(|v| v.parse().ok());
                }
                ("colors", _) => colors_start = before,
                ("symbols", _) => {
                    symbols_start = before;
                    name = attribute(&e, "id")?;
                }
                ("symbol", Some("symbols")) => {
                    let id = attribute(&e, "id")?.and_then(|v| v.parse::<u32>().ok());
                    let code = attribute(&e, "code")?;
                    if let (Some(id), Some("true")) = (id, attribute(&e, "is_hidden")?.as_deref()) {
                        hidden.insert(id);
                    }
                    if let (Some(id), Some(code)) = (id, code) {
                        codes.push((SymbolCode(code), id));
                    }
                }
                ("grid", Some("view")) => grid = Some(xml[before..after].to_string()),
                _ => {}
            }
            if is_start {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(too_deep());
                }
                stack.push(tag);
            }
        }

        Ok(Self {
            name: name.ok_or(OmapError::MissingElement("symbols"))?,
            scale_denominator: scale_denominator
                .ok_or(OmapError::MissingElement("georeferencing"))?,
            colors_xml: colors.ok_or(OmapError::MissingElement("colors"))?,
            symbols_xml: symbols.ok_or(OmapError::MissingElement("symbols"))?,
            grid_xml: grid.unwrap_or_default(),
            version: version.unwrap_or(CURRENT_VERSION),
            codes,
            hidden,
        })
    }

    /// Whether the symbol is marked `is_hidden="true"` in the file (not drawn by OOM).
    pub fn is_hidden(&self, id: u32) -> bool {
        self.hidden.contains(&id)
    }

    /// ISSprOM 2019 at 1:4000 as shipped with OOM.
    pub fn issprom_2019() -> Self {
        Self::from_omap_xml(ISSPROM_2019_4000).expect("embedded ISSprOM 2019 symbol set is valid")
    }

    /// ISSprOM 2019 as shipped for 1:4000, its symbols enlarged by `enlargement` (2.0 for 1:2000) and
    /// its scale 4000 / `enlargement`, as freemapper builds a sprint map. At 1.0 it is
    /// [`SymbolSet::issprom_2019`].
    pub fn issprom_2019_enlarged(enlargement: f64) -> Self {
        Self::issprom_2019().enlarged_issprom(enlargement)
    }

    /// This set, which is ISSprOM 2019 at 1:4000, with its symbols enlarged by `enlargement`; at 1.0 an
    /// unchanged copy. Codes, ids and hidden symbols stay, since enlarging changes sizes only.
    pub(crate) fn enlarged_issprom(&self, enlargement: f64) -> Self {
        if enlargement == 1.0 {
            return self.clone();
        }
        let mut set = self.clone();
        set.symbols_xml = enlarge_symbols(&self.symbols_xml, enlargement)
            .expect("embedded ISSprOM 2019 symbols are valid XML");
        // A whole number between 1000 and 4000.
        set.scale_denominator = (f64::from(self.scale_denominator) / enlargement).round() as u32;
        set
    }

    /// IOF symbol set for school orienteering maps 2019 at 1:1000.
    ///
    /// All ISSprOM 2019 symbols enlarged to 125 %, the border of paved areas (501, 501.10) as
    /// wide as an unpaved footpath (505.1), plus the six school symbols 321 and 541–545.
    pub fn school_2019() -> Self {
        let issprom = Self::issprom_2019();
        let mut symbols = enlarge_symbols(&issprom.symbols_xml, SCHOOL_SYMBOL_ENLARGEMENT)
            .expect("embedded ISSprOM 2019 symbols are valid XML");

        // IOF school set, 501: the edge line has the width of an unpaved footpath (505.1).
        let path_width: u32 = first_attribute_after(&symbols, r#" code="505.1""#, "line_width")
            .and_then(|w| w.parse().ok())
            .expect("ISSprOM 2019 defines 505.1");
        symbols = replace_first_attribute_after(
            &symbols,
            r#"<symbol type="2" id="108""#,
            "line_width",
            &path_width.to_string(),
        );
        // The edge inside the combined paved-area symbols is drawn half below the fill, so its
        // line is twice as wide as the visible part.
        for combined in [
            r#"<symbol type="16" id="104""#,
            r#"<symbol type="16" id="113""#,
        ] {
            symbols = replace_first_attribute_after(
                &symbols,
                combined,
                "line_width",
                &(2 * path_width).to_string(),
            );
        }

        let map = ISSPROM_2019_4000
            .replacen(&issprom.symbols_xml, &symbols, 1)
            .replacen(
                r#"<georeferencing scale="4000""#,
                r#"<georeferencing scale="1000""#,
                1,
            );
        Self::from_omap_xml(&map)
            .expect("generated school symbol set is valid")
            .with_additions(SCHOOL_2019_ADDITIONS)
    }

    /// This set plus the freemapper sheet symbols for the peripheral information (991–994).
    /// They are added unscaled: their sizes are absolute on paper.
    pub fn with_sheet_symbols(&self) -> Self {
        self.with_additions(SHEET_ADDITIONS)
    }

    /// This set plus freemapper's walkable area ([`WALKABLE_AREA_CODE`]) on a colour of its own behind
    /// all others. Existing priorities and ids stay.
    pub(crate) fn with_walkable_area(&self) -> Self {
        let count: usize = first_attribute_after(&self.colors_xml, "<colors ", "count")
            .and_then(|c| c.parse().ok())
            .expect("colours fragment has a count");
        let priority = count.to_string();
        let closing = self
            .colors_xml
            .rfind("</colors>")
            .expect("colours fragment is closed");
        let mut set = self.clone();
        set.colors_xml = format!(
            "{}{}\n</colors>",
            &self.colors_xml[..closing],
            WALKABLE_AREA_COLOUR.replace("{priority}", &priority)
        )
        .replacen(
            &format!(r#"<colors count="{count}""#),
            &format!(r#"<colors count="{}""#, count + 1),
            1,
        );
        set.with_additions(&WALKABLE_AREA_SYMBOL.replace("{priority}", &priority))
    }

    /// Appends symbols given one per line with `id="@"`; they get consecutive ids after the
    /// highest existing id, so existing ids stay unchanged.
    pub fn with_additions(&self, additions_xml: &str) -> Self {
        let mut next_id = self.max_id() + 1;
        let additions = additions_xml
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let symbol = line.replacen(r#"id="@""#, &format!(r#"id="{next_id}""#), 1);
                next_id += 1;
                symbol
            })
            .collect::<Vec<_>>();
        let count: usize = first_attribute_after(&self.symbols_xml, "<symbols ", "count")
            .and_then(|c| c.parse().ok())
            .expect("symbols fragment has a count");
        let closing = self
            .symbols_xml
            .rfind("</symbols>")
            .expect("symbols fragment is closed");
        let symbols = format!(
            "{}{}\n</symbols>",
            &self.symbols_xml[..closing],
            additions.join("\n")
        )
        .replacen(
            &format!(r#"<symbols count="{count}""#),
            &format!(r#"<symbols count="{}""#, count + additions.len()),
            1,
        );
        let map = format!(
            r#"<map version="{}"><georeferencing scale="{}"/>{}<barrier>{symbols}<view>{}</view></barrier></map>"#,
            self.version, self.scale_denominator, self.colors_xml, self.grid_xml
        );
        Self::from_omap_xml(&map).expect("symbol set with additions is valid")
    }

    /// Id of the first top-level symbol with the given code.
    pub fn id_for_code(&self, code: &str) -> Option<u32> {
        self.codes
            .iter()
            .find(|(c, _)| c.0 == code)
            .map(|(_, id)| *id)
    }

    /// Every top-level symbol as `(code, id)`, in file order.
    pub fn codes(&self) -> impl Iterator<Item = (&str, u32)> {
        self.codes.iter().map(|(c, id)| (c.0.as_str(), *id))
    }

    /// A copy that no longer finds the symbols whose code satisfies `drop` by code. A test aid for
    /// the apps; public because `cfg(test)` does not reach across crates.
    #[doc(hidden)]
    pub fn without_codes(&self, drop: impl Fn(&str) -> bool) -> Self {
        let mut set = self.clone();
        set.codes.retain(|(c, _)| !drop(&c.0));
        set
    }

    /// Code of the top-level symbol `id`, e.g. "601".
    pub fn code_of(&self, id: u32) -> Option<&str> {
        self.codes
            .iter()
            .find(|(_, i)| *i == id)
            .map(|(c, _)| c.0.as_str())
    }

    /// OOM type of the top-level symbol `id` (1 point, 2 line, 4 area, 8 text, 16 combined).
    pub fn symbol_type(&self, id: u32) -> Option<u32> {
        let marker = format!(r#"" id="{id}""#);
        self.symbols_xml
            .match_indices(r#"<symbol type=""#)
            .find_map(|(at, open)| {
                let rest = &self.symbols_xml[at + open.len()..];
                let digits = rest.find('"')?;
                rest[digits..]
                    .starts_with(&marker)
                    .then(|| rest[..digits].parse().ok())?
            })
    }

    /// Id and name of every top-level symbol, in file order.
    pub(crate) fn symbol_names(&self) -> Vec<(u32, String)> {
        use quick_xml::Reader;
        use quick_xml::events::Event;

        let mut reader = Reader::from_str(&self.symbols_xml);
        let mut names = Vec::new();
        // Open elements: `symbols` is 1 and holds only symbols, so each element that opens at 1 is a
        // top-level symbol; the parts of a point symbol open deeper.
        let mut depth = 0usize;
        loop {
            // The fragment was read when the set was built, so an error does not occur.
            let (e, opens) = match reader.read_event() {
                Ok(Event::Start(e)) => (e, true),
                Ok(Event::Empty(e)) => (e, false),
                Ok(Event::End(_)) => {
                    depth = depth.saturating_sub(1);
                    continue;
                }
                Ok(Event::Eof) | Err(_) => break,
                Ok(_) => continue,
            };
            if depth == 1 {
                let text = |name| attribute(&e, name).ok().flatten();
                if let (Some(id), Some(name)) =
                    (text("id").and_then(|id| id.parse().ok()), text("name"))
                {
                    names.push((id, name));
                }
            }
            depth += usize::from(opens);
        }
        names
    }

    pub fn symbol_count(&self) -> usize {
        self.codes.len()
    }

    pub fn max_id(&self) -> u32 {
        self.codes.iter().map(|(_, id)| *id).max().unwrap_or(0)
    }
}

/// Value of attribute `name` in the first tag at or after the first occurrence of `anchor`.
fn first_attribute_after<'a>(xml: &'a str, anchor: &str, name: &str) -> Option<&'a str> {
    let (start, end) = attribute_range_after(xml, anchor, name)?;
    Some(&xml[start..end])
}

fn replace_first_attribute_after(xml: &str, anchor: &str, name: &str, value: &str) -> String {
    match attribute_range_after(xml, anchor, name) {
        Some((start, end)) => format!("{}{value}{}", &xml[..start], &xml[end..]),
        None => xml.to_string(),
    }
}

fn attribute_range_after(xml: &str, anchor: &str, name: &str) -> Option<(usize, usize)> {
    let from = xml.find(anchor)?;
    let needle = format!(" {name}=\"");
    let start = from + xml[from..].find(&needle)? + needle.len();
    let end = start + xml[start..].find('"')?;
    Some((start, end))
}

/// Current byte offset of `reader` in its input.
pub(crate) fn position(reader: &quick_xml::Reader<&[u8]>) -> usize {
    usize::try_from(reader.buffer_position()).expect("XML input fits in memory")
}

/// Unescaped value of attribute `name`, if present. Public for the renderer's symbol reader; it
/// takes a quick-xml type, so a caller uses the same quick-xml version as this crate.
pub fn attribute(
    e: &quick_xml::events::BytesStart<'_>,
    name: &str,
) -> Result<Option<String>, OmapError> {
    let attr = e
        .try_get_attribute(name)
        .map_err(|err| OmapError::Xml(err.to_string()))?;
    attr.map(|a| {
        a.normalized_value(quick_xml::XmlVersion::Explicit1_0)
            .map(|v| v.into_owned())
    })
    .transpose()
    .map_err(|err| OmapError::Xml(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_attr<'a>(xml: &'a str, anchor: &str, name: &str) -> &'a str {
        first_attribute_after(xml, anchor, name).unwrap_or_else(|| panic!("{anchor} {name}"))
    }

    #[test]
    fn file_version_is_kept() {
        let map = |version: &str| {
            format!(
                r#"<map {version}><georeferencing scale="10000"/><colors count="0"></colors><barrier><symbols count="0" id="x"></symbols></barrier></map>"#
            )
        };
        let old = SymbolSet::from_omap_xml(&map(r#"version="8""#)).unwrap();
        assert_eq!(old.version, 8);
        assert_eq!(old.with_sheet_symbols().version, 8, "kept by additions");
        assert_eq!(SymbolSet::from_omap_xml(&map("")).unwrap().version, 9);
        assert_eq!(SymbolSet::issprom_2019().version, 9);
    }

    #[test]
    fn school_set() {
        let issprom = SymbolSet::issprom_2019();
        let school = SymbolSet::school_2019();
        assert_eq!(school.symbol_count(), 191);
        assert_eq!(school.scale_denominator, 1000);
        assert_eq!(school.name, "ISSprOM 2019");
        for (code, id) in [
            ("321", 185),
            ("541", 186),
            ("542", 187),
            ("543", 188),
            ("544", 189),
            ("545", 190),
        ] {
            assert_eq!(school.id_for_code(code), Some(id), "code {code}");
        }
        assert!(
            school
                .symbols_xml
                .starts_with(r#"<symbols count="191" id="ISSprOM 2019">"#)
        );

        let contour = r#"<symbol type="2" id="0" code="101""#;
        let base: f64 = first_attr(&issprom.symbols_xml, contour, "line_width")
            .parse()
            .unwrap();
        let enlarged = first_attr(&school.symbols_xml, contour, "line_width");
        assert_eq!(enlarged, format!("{}", (base * 1.25).round()));

        let path = first_attr(&school.symbols_xml, r#"code="505.1""#, "line_width");
        assert_eq!(path, "438");
        let edge = first_attr(
            &school.symbols_xml,
            r#"<symbol type="2" id="108""#,
            "line_width",
        );
        assert_eq!(edge, path, "visible edge 501.1 is as wide as 505.1");
        for id in ["104", "113"] {
            // The border of the combined symbols is drawn half below the brown fill.
            let combined = format!(r#"<symbol type="16" id="{id}""#);
            assert_eq!(
                first_attr(&school.symbols_xml, &combined, "line_width"),
                "876",
                "id {id}"
            );
        }

        let mut reader = quick_xml::Reader::from_str(&school.symbols_xml);
        while !matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {}
    }

    /// (top-level symbol id, element, attribute, value) for every size attribute in `xml`.
    fn size_attributes(xml: &str) -> Vec<(String, String, &'static str, f64)> {
        use quick_xml::events::Event;
        const SIZES: [(&str, &str); 3] = [
            ("line_symbol", "line_width"),
            ("point_symbol", "inner_radius"),
            ("point_symbol", "outer_width"),
        ];
        let mut reader = quick_xml::Reader::from_str(xml);
        let (mut depth, mut symbol_id) = (0, String::new());
        let mut sizes = Vec::new();
        loop {
            let (e, is_start) = match reader.read_event().unwrap() {
                Event::Start(e) => (e, true),
                Event::Empty(e) => (e, false),
                Event::End(_) => {
                    depth -= 1;
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            let tag = e.name().as_ref().to_string();
            if tag == "symbol" && depth == 1 {
                symbol_id = attribute(&e, "id").unwrap().unwrap();
            }
            for (element, name) in SIZES {
                if tag == element
                    && let Some(value) = attribute(&e, name).unwrap()
                {
                    sizes.push((symbol_id.clone(), tag.clone(), name, value.parse().unwrap()));
                }
            }
            if is_start {
                depth += 1;
            }
        }
        sizes
    }

    #[test]
    fn school_set_enlarges_every_issprom_size() {
        let issprom = size_attributes(&SymbolSet::issprom_2019().symbols_xml);
        let school = size_attributes(&SymbolSet::school_2019().symbols_xml);
        assert!(issprom.len() > 300, "{} sizes", issprom.len());
        // The school additions come after all ISSprOM symbols.
        assert!(school.len() > issprom.len());
        // 501 edge (108) and the combined paved areas (104, 113) are redefined by the norm.
        let redefined = ["104", "108", "113"];
        for (base, enlarged) in issprom.iter().zip(&school) {
            assert_eq!(
                (&base.0, &base.1, base.2),
                (&enlarged.0, &enlarged.1, enlarged.2)
            );
            if redefined.contains(&base.0.as_str()) && base.2 == "line_width" {
                continue;
            }
            assert_eq!(enlarged.3, (base.3 * 1.25).round(), "{base:?}");
        }
    }

    #[test]
    fn sheet_additions_extend_both_sets() {
        let school = SymbolSet::school_2019().with_sheet_symbols();
        assert_eq!(school.symbol_count(), 195);
        assert_eq!(school.id_for_code("321"), Some(185));
        for (code, id) in [("991", 191), ("992", 192), ("993", 193), ("994", 194)] {
            assert_eq!(school.id_for_code(code), Some(id), "code {code}");
        }
        assert!(
            school
                .symbols_xml
                .starts_with(r#"<symbols count="195" id="ISSprOM 2019">"#)
        );
        assert_eq!(school.scale_denominator, 1000);

        let sprint = SymbolSet::issprom_2019().with_sheet_symbols();
        assert_eq!(sprint.symbol_count(), 189);
        assert_eq!(sprint.id_for_code("991"), Some(185));
        assert_eq!(sprint.scale_denominator, 4000);
        assert_eq!(
            first_attr(&sprint.symbols_xml, r#"code="994""#, "line_width"),
            "250"
        );
        let title = r#"code="991""#;
        assert_eq!(first_attr(&sprint.symbols_xml, title, "size"), "5000");
        assert_eq!(first_attr(&sprint.symbols_xml, title, "bold"), "true");
    }

    #[test]
    fn issprom_codes() {
        let set = SymbolSet::issprom_2019();
        for (code, id) in [
            ("101", 0),
            ("102", 2),
            ("103", 5),
            ("501", 104),
            ("501.5", 105),
            ("501.1", 108),
            ("520", 139),
            ("521", 141),
            ("522", 145),
        ] {
            assert_eq!(set.id_for_code(code), Some(id), "code {code}");
        }
        assert_eq!(set.id_for_code("9999"), None);
        assert_eq!(set.symbol_count(), 185);
        assert_eq!(set.max_id(), 184);
        assert_eq!(set.name, "ISSprOM 2019");
        assert_eq!(set.scale_denominator, 4000);
        assert!(set.colors_xml.starts_with(r#"<colors count="32">"#));
        assert!(set.colors_xml.ends_with("</colors>"));
        assert!(
            set.symbols_xml
                .starts_with(r#"<symbols count="185" id="ISSprOM 2019">"#)
        );
        assert!(set.symbols_xml.ends_with("</symbols>"));
        assert!(set.grid_xml.starts_with("<grid "));
    }
}
