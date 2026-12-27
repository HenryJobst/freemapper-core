// SPDX-License-Identifier: AGPL-3.0-or-later

//! Reader for Purple Pen's native event files (`.ppen`).
//!
//! The format follows Purple Pen's own reader and writer: `src/PurplePenCore/EventDB.cs` (the
//! `ReadAttributesAndContent` methods of `Event`, `ControlPoint`, `Course`, `CourseControl`, `Leg` and
//! `Special`, and `EventDB.Load`), `CircleGap.cs`, `QueryEvent.cs` (`GetLegFlagging`, `GetControlGaps`),
//! `CourseView.cs` (`CircleGapScale`) and `ExportXml.cs` (codes for controls without one) on GitHub
//! `petergolde/PurplePen`, commit `201417f97bb69302e3e0db123f428870e0914515` (2026-11-07).
//!
//! The root `course-scribe-event` holds, in this order, one `event`, the `control`s, `course`s,
//! `course-control`s, `leg`s and `special-object`s; objects refer to each other by their `id`. The reader
//! accepts them in any order. All positions are map mm with y up; the reader keeps them as they are and the
//! fit decides the axis (ADR 0032).
//!
//! - Controls: `kind` start, normal, finish, crossing-point and map-exchange map to [`ControlKind`];
//!   map-issue reads as a start and is noted. Only normal controls have a `code`; the others get the codes
//!   Purple Pen's IOF XML export gives them, counted per kind in file order: `STA1`, `XCHG1`, `FIN1`,
//!   `CROSS1`, and `ISSUE1` for map issue points (the export leaves those out). `description box="C".."H"`
//!   with `iof-2004-ref` fills [`Description::columns`] (`box="all"`, the one symbol of a finish or crossing
//!   point, goes to column C); text in box F is kept as [`Description::column_f_text`]. The standard is the
//!   event's `standards/@description`, 2004 when missing.
//! - Ids: `control/@id` and `course/@id` become [`Control::id`] and [`Course::id`], so a writer can refer to
//!   the same objects again; an id outside `u32` reads as `None`.
//! - Courses: `first` starts a chain of `course-control`s linked by `next`. A course-control with a
//!   `variation` (fork or loop) makes the course a variation course; [`read_ppen`] leaves it out and notes it,
//!   [`read_ppen_with_variations`] also returns its graph (see [`crate::variation`]). Courses are
//!   sorted by `order`. `options/@print-scale` is the print scale hint, `@climb` and `@course-length` the
//!   climb and length, `secondary-title` [`Course::secondary_title`]. `options/@load` is [`Course::load`] (a
//!   negative load reads as none), `@hide-from-reports` [`Course::hide_from_reports`] and `first/@control-number`
//!   [`Course::first_control_number`] (a number below 1 is refused, as Purple Pen refuses it). `map-exchange="true"` at a normal control
//!   sets [`Stop::kind`], and `map-flip="true"` with it [`Stop::map_flip`].
//!   `number-location` is the number text centre relative to the control, kept as an [`Offset`]. The
//!   control's `all-controls-code-angle` places the code in the all-controls view only and is not read.
//! - Circle gaps are stored per control and per scale (`circle-gaps scale` as `start:stop,...` in degrees,
//!   older files as a 32-bit string in `gaps`); a course uses the entry for its circle-gap scale, which is
//!   its print scale unless `course-appearance/@scale-sizes` says otherwise. The load-time fixes of
//!   `EventDB.FixControlPointGaps` are applied on lookup, without copying entries; old gaps (scale 0)
//!   are also the fallback for a scale without an entry of its own.
//! - Legs belong to an ordered pair of controls (`start-control`, `end-control`) and carry `bends`, `gaps`
//!   (start and length along the leg) and `flagging`. A leg is a marked route when its flagging is `all`, or
//!   when Purple Pen flags it on its own: from a map issue point, into a map exchange control, or into a
//!   finish whose symbol is 14.1. A leg flagged in part (`beginning-part`, `end-part`, `map-issue-middle`, each
//!   with its point `x` and `y`) is no marked route and keeps the kind and the point in [`Leg::flag_part`] (a leg
//!   from a map issue point is a marked route and keeps `map-issue-middle` all the same); one
//!   without its point, or of an unknown kind, is drawn as a normal leg and noted.
//! - Special objects map to [`Special`]; see `special()`. The courses of a special are `courses/@all` or a
//!   list of course ids; id 0 is the all-controls view and has no course of its own.
//!
//! - Notes for settings the overprint cannot honour: `labels/@label-kind` other than sequence (normal) or code
//!   (score) (`course:label-kind`), and flagging the model cannot hold (an unknown kind, a part without its point).
//! - Limits: those of the IOF reader (ADR 0019), `MAX_CODE_LEN` and `MAX_NAME_LEN` per code and name, at most
//!   `MAX_COURSES` distinct course ids per special. Legs, controls and a special's course list are shared,
//!   so every copy into the result is paid from two budgets for the whole read: `MAX_TOTAL_POINTS` (bends,
//!   leg and circle gap ranges, special points) and `MAX_TOTAL_TEXT_BYTES` (codes, names, standards). A variation
//!   course is skipped before anything is copied.
//!
//! Elements Purple Pen writes but the overprint does not need (punch patterns, print areas, relay settings
//! and the like) are skipped silently (`labels` is read for the note above); any other element is noted once
//! by name.

pub mod write;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use quick_xml::events::BytesStart;

use super::CourseError;
use super::description_texts::{ControlTexts, DescriptionKind, DescriptionTexts};
use super::extras::{
    Appearance, ControlExtras, CustomSymbol, EventExtras, MAX_EXTRA_TEXT_CHARS, MAX_PUNCH_SIZE,
    MAX_SYMBOL_TEXTS, MapIssueAt, PpenExtras, PunchCard, PunchPattern, PurpleBlend, StopExtras,
    SymbolText,
};
use super::model::*;
use super::parts::PartData;
use super::variation::{
    LegEnd, LegSpec, MAX_BRANCH_LETTERS, RawNode, RawSplit, RefusedCourse, SplitKind,
    VariationCourse, VariationError, Variations, link, make_leg,
};
use super::xml::{Handler, Notes, TextBudget, attr, bounded, drive, local, number};

/// Parses the bytes of a Purple Pen `.ppen` file.
pub fn read_ppen(bytes: &[u8]) -> Result<RawEvent, CourseError> {
    let mut state = State::default();
    drive(bytes, &mut state)?;
    state.finish().map(|(event, _)| event)
}

/// Reads a `.ppen` like [`read_ppen`] and also returns the look of its text and line special objects
/// ([`SpecialStyles`], keyed by the index in `RawEvent::specials`): the font, box and colour of a text and the
/// appearance of a line. The event is the one `read_ppen` returns.
pub fn read_ppen_styled(bytes: &[u8]) -> Result<(RawEvent, SpecialStyles), CourseError> {
    let mut state = State::default();
    drive(bytes, &mut state)?;
    state
        .finish_styled()
        .map(|(event, _, styles)| (event, styles))
}

/// Reads a `.ppen` like [`read_ppen_styled`] and also returns what the model leaves out ([`PpenExtras`]):
/// punch patterns and the punch card, own texts and text lines, custom symbol texts, the description standard
/// and language, the look of the course and the place of a map issue point. The event and the styles are the
/// ones `read_ppen_styled` returns. The extras are paid from the text budget of the read like the codes and
/// names are, so this reader can refuse a file the others read when its texts add up to more than
/// `MAX_TOTAL_TEXT_BYTES`; a text longer than [`MAX_EXTRA_TEXT_CHARS`] and a punch pattern that is not a
/// square of 1 to [`MAX_PUNCH_SIZE`] dots an edge are refused at once.
pub fn read_ppen_full(bytes: &[u8]) -> Result<(RawEvent, SpecialStyles, PpenExtras), CourseError> {
    let mut state = State {
        keep_extras: true,
        keep_texts: true,
        ..State::default()
    };
    drive(bytes, &mut state)?;
    state
        .finish_full()
        .map(|(event, _, styles, extras)| (event, styles, extras))
}

/// Reads a `.ppen` like [`read_ppen_styled`] and also returns the settings of its `course-appearance` element,
/// `None` without one. Unlike [`read_ppen_full`] it reads no other extra, so it refuses no file that
/// `read_ppen_styled` reads. A setting that is no finite number or no boolean makes the inner result an error that
/// names it; the event and the styles are still good. `descriptions_purple` and `ocad_overprint` stay `None`.
#[allow(clippy::type_complexity)]
pub fn read_ppen_with_appearance(
    bytes: &[u8],
) -> Result<
    (
        RawEvent,
        SpecialStyles,
        Result<Option<Appearance>, CourseError>,
    ),
    CourseError,
> {
    let mut state = State {
        appearance: Some(Ok(None)),
        ..State::default()
    };
    drive(bytes, &mut state)?;
    let appearance = state.appearance.take().unwrap_or(Ok(None));
    state
        .finish_styled()
        .map(|(event, _, styles)| (event, styles, appearance))
}

/// Reads the texts of the control descriptions of a `.ppen` ([`DescriptionTexts`]). A text longer than
/// [`MAX_EXTRA_TEXT_CHARS`], more than [`MAX_SYMBOL_TEXTS`] symbol texts and an unusable attribute of a symbol text
/// (`show-key`, `plural`, a name that is too long) are errors that name it, although
/// [`read_ppen_styled`] reads such a file: a caller prints the courses without their texts then. Punch patterns
/// and the look of the course are not looked at.
pub fn read_ppen_descriptions(bytes: &[u8]) -> Result<DescriptionTexts, CourseError> {
    let mut state = State {
        keep_texts: true,
        ..State::default()
    };
    drive(bytes, &mut state)?;
    state.finish_texts()
}

/// Reads what a `.ppen` says about single course parts ([`PartData`]): which parts show the finish
/// (`part-options`) and which special objects are limited to a part (`part` in their course list). A `part` that
/// is no number from 0 on is ignored.
pub fn read_ppen_parts(bytes: &[u8]) -> Result<PartData, CourseError> {
    let mut state = State {
        keep_parts: true,
        ..State::default()
    };
    drive(bytes, &mut state)?;
    state.finish_parts()
}

/// Parses the bytes of a Purple Pen `.ppen` file, and keeps the courses with forks and loops that
/// [`read_ppen`] leaves out as [`Variations`]. The event is the one `read_ppen` returns. The variation courses
/// have their own point and text budgets, so this may use up to a second budget; a course that exceeds it is
/// refused ([`VariationError::TooLarge`]) and leaves the budget partly spent for the courses after it.
pub fn read_ppen_with_variations(bytes: &[u8]) -> Result<(RawEvent, Variations), CourseError> {
    let mut state = State {
        keep_variations: true,
        ..State::default()
    };
    drive(bytes, &mut state)?;
    state.finish()
}

const ROOT: &str = "course-scribe-event";
/// Course-controls and legs in one file; enough for every course at its stop limit.
const MAX_COURSE_CONTROLS: usize = MAX_COURSES * MAX_STOPS_PER_COURSE;
/// Scales with their own circle gaps at one control.
const MAX_GAP_SCALES: usize = 256;
/// Purple Pen's default print scale of a course without `options`.
const DEFAULT_PRINT_SCALE: f64 = 15000.0;

/// The special object kinds the reader reads; `text`, `image` and `descriptions` also need a box (two
/// locations).
const KNOWN_SPECIALS: &[&str] = &[
    "first-aid",
    "water",
    "forbidden-route",
    "boundary",
    "line",
    "out-of-bounds",
    "dangerous-area",
    "white-out",
    "text",
    "registration-mark",
    "optional-crossing-point",
    "temporary-construction",
    "image",
    "descriptions",
    "rectangle",
    "ellipse",
];

/// Whether the reader reads a special object of this `kind` with `locations` locations (`None` for what it
/// leaves out): the note it gives otherwise.
fn special_unread(kind: &str, locations: usize) -> Option<String> {
    if !KNOWN_SPECIALS.contains(&kind) {
        return Some(format!("special:{kind}"));
    }
    (matches!(
        kind,
        "text" | "image" | "descriptions" | "rectangle" | "ellipse"
    ) && locations < 2)
        .then(|| format!("special:{kind} without a box"))
}

/// Whether the reader reads this special object.
fn special_read(kind: &str, locations: usize) -> bool {
    special_unread(kind, locations).is_none()
}

/// Takes `n` points from the output budget of one read (bends, gap ranges and special points over all
/// courses), so that shared legs and controls cannot multiply into an unbounded result.
fn spend(left: &mut usize, n: usize) -> Result<(), CourseError> {
    *left = left.checked_sub(n).ok_or_else(|| {
        CourseError::Limit(format!(
            "more than {MAX_TOTAL_POINTS} points, gaps and special points in all courses together"
        ))
    })?;
    Ok(())
}

/// Purple Pen's load-time circle-gap fixes (`EventDB.FixControlPointGaps`), applied on lookup.
struct GapRules {
    map_key: i64,
    course_keys: HashSet<i64>,
    /// The largest key fix 1 would create from old gaps.
    max_old_key: i64,
    /// Fix 2: with item scaling, a scale without gaps takes those of the largest scale.
    copy_to: Option<i64>,
}

impl GapRules {
    /// Fix 1: old gaps (scale 0) replace the entries of the map scale and of every course print scale.
    fn fixed<'a>(&self, c: &'a PControl, key: i64) -> Option<&'a Vec<(f64, f64)>> {
        let old = c.gaps.get(&0);
        if old.is_some() && (key == self.map_key || self.course_keys.contains(&key)) {
            old
        } else if key != 0 {
            c.gaps.get(&key)
        } else {
            None
        }
    }

    /// The gaps of `c` at the circle-gap scale `key`. Old gaps (scale 0) are the fallback for a scale
    /// without an entry of its own.
    fn gaps_at<'a>(&self, c: &'a PControl, key: i64) -> &'a [(f64, f64)] {
        if let Some(g) = self.fixed(c, key) {
            return g;
        }
        if self.copy_to == Some(key) {
            let explicit = c.gaps.keys().copied().filter(|k| *k != 0).max();
            let old = c.gaps.contains_key(&0).then_some(self.max_old_key);
            if let Some(from) = explicit.into_iter().chain(old).max()
                && let Some(g) = self.fixed(c, from)
            {
                return g;
            }
        }
        c.gaps.get(&0).map_or(&[], Vec::as_slice)
    }
}

/// The children Purple Pen knows below `parent` (whose parent is `grand`), or `None` if the reader does not
/// look inside `parent`.
fn known_children(parent: &str, grand: &str) -> Option<&'static [&'static str]> {
    Some(match (grand, parent) {
        (_, ROOT) => &[
            "event",
            "control",
            "course",
            "course-control",
            "leg",
            "special-object",
        ],
        (ROOT, "event") => &[
            "standards",
            "title",
            "notes",
            "map",
            "all-controls",
            "numbering",
            "punch-card",
            "course-appearance",
            "print-area",
            "descriptions",
            "ocad",
            "custom-symbol-text",
            "livelox",
        ],
        ("event", "custom-symbol-text") => &["text"],
        (ROOT, "control") => &[
            "code",
            "location",
            "description",
            "description-text",
            "gaps",
            "circle-gaps",
            "punch-pattern",
            "description-text-line",
        ],
        (ROOT, "course") => &[
            "name",
            "secondary-title",
            "first",
            "print-area",
            "options",
            "labels",
            "part-options",
            "relay",
            "relay-branch",
            "variation-naming",
        ],
        (ROOT, "course-control") => &[
            "next",
            "variation",
            "number-location",
            "description-text-line",
        ],
        (ROOT, "leg") => &["flagging", "bends", "gaps"],
        ("leg", "bends") => &["location"],
        ("leg", "gaps") => &["gap"],
        (ROOT, "special-object") => &[
            "text",
            "font",
            "location",
            "appearance",
            "courses",
            "image-data",
        ],
        ("special-object", "courses") => &["course"],
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PKind {
    Normal,
    Start,
    MapIssue,
    Finish,
    CrossingPoint,
    MapExchange,
}

struct PControl {
    id: i64,
    kind: PKind,
    code: Option<String>,
    position: Option<RawPoint>,
    columns: [Option<String>; 6],
    column_f_text: Option<String>,
    has_description: bool,
    /// Circle gaps by scale (0 = every scale, from older files).
    gaps: HashMap<i64, Vec<(f64, f64)>>,
    /// What `read_ppen_full` keeps of the control (empty for the other readers).
    extras: ControlExtras,
    /// `punch-pattern/@size` of the open element.
    punch_size: usize,
}

struct PCourse {
    id: i64,
    name: String,
    kind: CourseKind,
    order: i64,
    first: Option<i64>,
    print_scale: Option<f64>,
    climb: Option<f64>,
    length: Option<f64>,
    secondary_title: Option<String>,
    load: Option<u32>,
    hide_from_reports: bool,
    first_number: u32,
    score_column: ScoreColumn,
    description_kind: DescriptionKind,
}

/// The value of `options/@score-column`, read as Purple Pen does (`ReadScoreColumnAttribute`): `A`, `B`, `H` or
/// `none` in any case; anything else, and no attribute, is column A. It counts for score courses only.
fn score_column(value: Option<&str>) -> ScoreColumn {
    match value.map(str::trim) {
        Some(t) if t.eq_ignore_ascii_case("b") => ScoreColumn::B,
        Some(t) if t.eq_ignore_ascii_case("h") => ScoreColumn::H,
        Some(t) if t.eq_ignore_ascii_case("none") => ScoreColumn::None,
        _ => ScoreColumn::A,
    }
}

struct PCc {
    control: i64,
    next: Option<i64>,
    /// A `variation` attribute or `<variation>` children: the course-control splits the course.
    split: Option<PSplit>,
    map_exchange: bool,
    map_flip: bool,
    points: Option<u32>,
    number_at: Option<Offset>,
    /// The text lines of the visit (`read_ppen_full` only).
    lines: StopExtras,
}

/// The fork or loop data of a course-control.
#[derive(Default)]
struct PSplit {
    /// The `variation` attribute; `None` when only `<variation>` children are there.
    kind: Option<String>,
    end: Option<i64>,
    members: Vec<i64>,
    /// More entries than a course may have branches, or an entry that is no number.
    overflow: bool,
    bad_entry: bool,
}

#[derive(Default)]
struct PLeg {
    start: i64,
    end: i64,
    flagging: Option<String>,
    flag_at: Option<RawPoint>,
    bends: Vec<RawPoint>,
    gaps: Vec<(f64, f64)>,
}

/// The look of a special object that `Special` does not carry.
enum Style {
    None,
    Text(TextStyle),
    Line(LineAppearance),
}

struct PSpecial {
    id: Option<u32>,
    kind: String,
    locations: Vec<RawPoint>,
    all: bool,
    /// Distinct course ids, in file order.
    courses: Vec<i64>,
    course_set: HashSet<i64>,
    text: String,
    font_height: Option<f64>,
    font_name: Option<String>,
    bold: bool,
    italic: bool,
    appearance: Option<PAppearance>,
    orientation: Option<f64>,
    stretch: Option<f64>,
    image_format: String,
    image_data: String,
    /// Per listed course, the parts it is limited to; `None` once it is listed without one (`read_ppen_parts`
    /// only).
    parts: HashMap<i64, Option<BTreeSet<u32>>>,
}

/// Purple Pen's `part` attribute, which counts from 0, as a part number from 1; `None` without one and for
/// anything else.
fn part_number(e: &BytesStart<'_>) -> Option<u32> {
    let v = attr(e, "part").ok().flatten()?;
    v.trim().parse::<u32>().ok()?.checked_add(1)
}

/// `special-object/appearance`, as far as the model keeps it.
#[derive(Default)]
struct PAppearance {
    line_kind: Option<LineKind>,
    color: Option<SpecialColor>,
    width: Option<f64>,
    gap: Option<f64>,
    dash: Option<f64>,
    columns: Option<u32>,
    corner_radius: Option<f64>,
    /// A colour or line kind the model has no value for.
    unknown: Option<&'static str>,
}

/// `SpecialColor.Parse`: a named colour or four comma-separated CMYK numbers.
fn special_color(v: &str) -> Option<SpecialColor> {
    match v.trim() {
        "black" => Some(SpecialColor::Black),
        "purple" => Some(SpecialColor::Purple),
        "lower-purple" => Some(SpecialColor::LowerPurple),
        t => {
            let n: Vec<f64> = t
                .split(',')
                .map(|p| p.trim().parse::<f64>().ok().filter(|v| v.is_finite()))
                .collect::<Option<_>>()?;
            match n[..] {
                [c, m, y, k] => Some(SpecialColor::Cmyk { c, m, y, k }),
                _ => None,
            }
        }
    }
}

/// `CourseView.CourseObjRatio`: map mm per mm of a course symbol's nominal size. `ScaleRatio` (print scale
/// over map scale, 1 when either is unknown) without item scaling; 1 relative to the map; 15000 over the map
/// scale relative to 1:15000. The print scale defaults to 15000.
pub fn course_obj_ratio(
    scaling: ItemScaling,
    map_scale: Option<f64>,
    print_scale: Option<f64>,
) -> f64 {
    let print = print_scale.unwrap_or(DEFAULT_PRINT_SCALE);
    let map = map_scale.filter(|m| *m > 0.0 && m.is_finite());
    let ratio = match (scaling, map) {
        (_, None) => 1.0,
        (ItemScaling::None, Some(m)) if print > 0.0 && print.is_finite() => print / m,
        (ItemScaling::None, Some(_)) => 1.0,
        (ItemScaling::RelativeToMap, Some(_)) => 1.0,
        (ItemScaling::RelativeTo15000, Some(m)) => 15000.0 / m,
    };
    // Purple Pen rounds a ratio this close to 1 to 1.
    if (ratio - 1.0).abs() < 1e-5 {
        1.0
    } else {
        ratio
    }
}

/// `CourseView.CircleGapScale` of a course, rounded as Purple Pen keys the gaps: the scale whose circle gaps
/// the course uses. The writer keys the gaps it writes the same way.
fn gap_key(scaling: ItemScaling, map_scale: Option<f64>, print_scale: Option<f64>) -> i64 {
    let print = print_scale.unwrap_or(DEFAULT_PRINT_SCALE);
    let s = match scaling {
        ItemScaling::None => print,
        ItemScaling::RelativeToMap => map_scale.unwrap_or(0.0),
        ItemScaling::RelativeTo15000 => 15000.0,
    };
    s.round() as i64
}

#[derive(Default)]
struct State {
    stack: Vec<String>,
    /// The caller wants the graphs of the variation courses; `read_ppen` does not, and its result must not
    /// depend on them in any way.
    keep_variations: bool,
    /// Per open element: the reader knows it and reads it.
    known: Vec<bool>,
    seen_root: bool,
    text: String,
    notes: Notes,
    title: Option<String>,
    map_scale: Option<f64>,
    standard: Option<String>,
    item_scaling: ItemScaling,
    gaps_scaled: bool,
    controls: Vec<PControl>,
    control_ids: HashSet<i64>,
    courses: Vec<PCourse>,
    course_ids: HashSet<i64>,
    ccs: HashMap<i64, PCc>,
    cc_count: usize,
    legs: HashMap<(i64, i64), PLeg>,
    leg_count: usize,
    specials: Vec<PSpecial>,
    control: Option<PControl>,
    /// `box` and `iof-2004-ref` of the open `description`.
    desc: Option<(String, Option<String>)>,
    /// `scale` of the open control `gaps` or `circle-gaps`.
    gap_scale: i64,
    course: Option<PCourse>,
    cc: Option<(i64, PCc)>,
    leg: Option<PLeg>,
    special: Option<PSpecial>,
    /// The caller wants [`PpenExtras`] (`read_ppen_full`); the other readers skip all of it.
    keep_extras: bool,
    /// The caller wants the texts of the description (`read_ppen_full`, `read_ppen_descriptions`).
    keep_texts: bool,
    /// The caller wants the part data (`read_ppen_parts`).
    keep_parts: bool,
    /// The part data; while reading only `show_finish` is filled.
    part_data: PartData,
    /// The `course-appearance` read for `read_ppen_with_appearance`; `None` when the caller does not want it.
    appearance: Option<Result<Option<Appearance>, CourseError>>,
    /// The event-level extras read so far.
    extras: EventExtras,
    /// `event/custom-symbol-text` and its open `text`, and how many texts the event has.
    symbol: Option<CustomSymbol>,
    symbol_text: Option<SymbolText>,
    symbol_count: usize,
    /// `location` of the open `description-text-line`: `Some(true)` for before.
    line_before: Option<bool>,
    /// The text of the element that just closed, as written (not trimmed).
    raw: String,
}

fn int(e: &BytesStart<'_>, name: &str, what: &str) -> Result<Option<i64>, CourseError> {
    attr(e, name)?
        .map(|v| {
            v.trim()
                .parse::<i64>()
                .map_err(|_| CourseError::Xml(format!("bad number in {what}/@{name}: {v:?}")))
        })
        .transpose()
}

fn need_int(e: &BytesStart<'_>, name: &str, what: &str) -> Result<i64, CourseError> {
    int(e, name, what)?.ok_or_else(|| CourseError::Xml(format!("<{what}> lacks {name}")))
}

fn float(e: &BytesStart<'_>, name: &str, what: &str) -> Result<Option<f64>, CourseError> {
    attr(e, name)?
        .map(|v| number(&v, &format!("{what}/@{name}")))
        .transpose()
}

fn boolean(e: &BytesStart<'_>, name: &str, what: &str) -> Result<bool, CourseError> {
    match attr(e, name)?.as_deref().map(str::trim) {
        None | Some("false") | Some("0") => Ok(false),
        Some("true") | Some("1") => Ok(true),
        Some(v) => Err(CourseError::Xml(format!(
            "bad boolean in {what}/@{name}: {v:?}"
        ))),
    }
}

/// A boolean attribute that may be absent.
fn opt_bool(e: &BytesStart<'_>, name: &str, what: &str) -> Result<Option<bool>, CourseError> {
    match attr(e, name)? {
        None => Ok(None),
        Some(_) => boolean(e, name, what).map(Some),
    }
}

/// `raw` if it has at most [`MAX_EXTRA_TEXT_CHARS`] characters, else a `Limit` error naming `what`.
fn extra_text(raw: &str, what: &str) -> Result<String, CourseError> {
    bounded(raw, MAX_EXTRA_TEXT_CHARS, what)
}

fn point(e: &BytesStart<'_>, what: &str) -> Result<RawPoint, CourseError> {
    let get = |n: &str| -> Result<f64, CourseError> {
        float(e, n, what)?.ok_or_else(|| CourseError::Xml(format!("<{what}> lacks {n}")))
    };
    Ok(RawPoint {
        x_mm: get("x")?,
        y_mm: get("y")?,
    })
}

fn too_many_points() -> CourseError {
    CourseError::Limit(format!(
        "more than {MAX_POINTS_PER_PATH} points in one path"
    ))
}

/// A scale denominator as a whole number, if it is one.
fn scale(v: f64) -> Option<u32> {
    (v >= 1.0 && v <= f64::from(u32::MAX)).then(|| v.round() as u32)
}

/// `CircleGap.DecodeGaps`: `start:stop` pairs separated by commas; malformed pairs are skipped.
fn decode_gaps(text: &str) -> Result<Vec<(f64, f64)>, CourseError> {
    let mut out = Vec::new();
    for pair in text.split(',') {
        let mut it = pair.split(':');
        if let (Some(a), Some(b), None) = (it.next(), it.next(), it.next())
            && let (Ok(a), Ok(b)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>())
            && a.is_finite()
            && b.is_finite()
        {
            if out.len() >= MAX_POINTS_PER_PATH {
                return Err(too_many_points());
            }
            out.push((a, b));
        }
    }
    Ok(out)
}

/// `CircleGap.ComputeCircleGaps`: an old-style 32-bit string, most significant bit first. Bit `i` covers
/// `i·11.25°` to `(i+1)·11.25°` counter-clockwise from east; a clear bit is a gap.
fn bit_gaps(text: &str) -> Result<Vec<(f64, f64)>, CourseError> {
    let bits = u32::from_str_radix(text.trim(), 2)
        .map_err(|_| CourseError::Xml(format!("bad circle gaps {text:?}")))?;
    if bits == u32::MAX {
        return Ok(Vec::new());
    }
    if bits == 0 {
        return Ok(vec![(-360.0, 0.0)]);
    }
    let bit = |i: i32| bits & (1u32 << (i & 31)) != 0;
    let first = (0..32).find(|&i| !bit(i) && bit(i - 1)).unwrap_or(0);
    let mut gaps = Vec::new();
    let mut gap_start = first;
    for i in first..first + 32 {
        if bit(i) && !bit(i - 1) {
            gaps.push((
                f64::from(gap_start) * 360.0 / 32.0,
                f64::from(i) * 360.0 / 32.0,
            ));
        } else if !bit(i) && bit(i - 1) {
            gap_start = i;
        }
    }
    Ok(simplify_gaps(gaps))
}

/// `CircleGap.SimplifyGaps`: `stop` into 0..360 and `start` below it, sorted, overlaps merged.
fn simplify_gaps(gaps: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = gaps
        .into_iter()
        .filter(|(a, b)| b > a)
        .map(|(a, b)| {
            let stop = b.rem_euclid(360.0);
            let mut start = a.rem_euclid(360.0);
            if start > stop {
                start -= 360.0;
            }
            (start, stop)
        })
        .collect();
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut i = 0;
    while i + 1 < out.len() {
        if out[i].1 >= out[i + 1].0 {
            out[i].1 = out[i].1.max(out[i + 1].1);
            out.remove(i + 1);
        } else {
            i += 1;
        }
    }
    while out.len() >= 2 && out[0].0 < out[out.len() - 1].1 - 360.0 {
        let last = out.remove(out.len() - 1);
        out[0].0 = last.0 - 360.0;
    }
    out
}

impl PLeg {
    fn spec(&self) -> LegSpec {
        LegSpec {
            flagging: self.flagging.clone(),
            flag_at: self.flag_at,
            bends: self.bends.clone(),
            gaps: self.gaps.clone(),
        }
    }
}

/// What the leg rules need to know about a leg's control.
fn leg_end(c: &PControl) -> LegEnd {
    LegEnd {
        map_issue: c.kind == PKind::MapIssue,
        map_exchange: c.kind == PKind::MapExchange,
        finish_14_1: c.kind == PKind::Finish && c.columns[0].as_deref() == Some("14.1"),
    }
}

/// The stop of course-control `cc` at control `c` (code `code`), with its circle `gaps`.
fn make_stop(
    cc: &PCc,
    c: &PControl,
    code: &str,
    gaps: &[(f64, f64)],
    text: &mut TextBudget,
) -> Result<Stop, CourseError> {
    Ok(Stop {
        control: text.copy(code)?,
        kind: (cc.map_exchange && c.kind == PKind::Normal).then_some(ControlKind::MapExchange),
        // Purple Pen honours the flip only at a map exchange.
        number: None,
        number_text_at: cc.number_at,
        circle_gaps: gaps.to_vec(),
        map_flip: cc.map_flip && cc.map_exchange,
        points: cc.points,
    })
}

/// What the graph of a variation course is built from.
struct Env<'a> {
    controls: &'a [PControl],
    codes: &'a [String],
    /// Control id to index in `controls`.
    position: &'a HashMap<i64, usize>,
    ccs: &'a HashMap<i64, PCc>,
    legs: &'a HashMap<(i64, i64), PLeg>,
    rules: &'a GapRules,
}

/// The fork or loop of course-control `id`, checked on its own.
fn raw_split(id: i64, cc: &PCc) -> Result<Option<RawSplit>, VariationError> {
    let Some(s) = &cc.split else {
        return Ok(None);
    };
    let kind = match s.kind.as_deref() {
        None => return Err(VariationError::BranchesWithoutVariation { id }),
        Some("fork") => SplitKind::Fork,
        Some("loop") => SplitKind::Loop,
        Some(value) => {
            return Err(VariationError::UnknownKind {
                id,
                value: value.to_string(),
            });
        }
    };
    let end = s.end.ok_or(VariationError::MissingEnd { id })?;
    // A loop lists its exit and at least one body.
    let least = if kind == SplitKind::Loop { 2 } else { 1 };
    if s.members.len() < least || s.bad_entry {
        return Err(VariationError::MissingBranches { id });
    }
    if s.overflow {
        return Err(VariationError::TooManyBranches);
    }
    Ok(Some(RawSplit {
        kind,
        end,
        members: s.members.clone(),
    }))
}

/// The graph of the variation course `pc`, starting at its first course-control. `place` is the position the
/// course would have in the event's courses, its circle-gap scale and its course object ratio. A limit of
/// the course's own budgets refuses the course ([`VariationError::TooLarge`]), never the file.
fn build_variation_course(
    env: &Env<'_>,
    pc: &PCourse,
    (at, gap_key, ratio): (usize, i64, f64),
    text: &mut TextBudget,
    budget: &mut usize,
) -> Result<VariationCourse, VariationError> {
    let too_large = |_: CourseError| VariationError::TooLarge;
    if pc.kind == CourseKind::Score {
        return Err(VariationError::Score);
    }
    // Every course-control the splits can lead to, the first one first.
    let mut raw: Vec<RawNode> = Vec::new();
    let mut seen = HashSet::new();
    let mut todo: Vec<i64> = pc.first.into_iter().collect();
    let mut controls_used: Vec<usize> = Vec::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        if raw.len() >= MAX_STOPS_PER_COURSE {
            return Err(VariationError::TooManyStops);
        }
        let cc = env.ccs.get(&id).ok_or(VariationError::Undefined { id })?;
        let split = raw_split(id, cc)?;
        let &i = env
            .position
            .get(&cc.control)
            .ok_or(VariationError::Control { id: cc.control })?;
        let c = &env.controls[i];
        if c.position.is_none() {
            return Err(VariationError::Control { id: c.id });
        }
        let gaps = env.rules.gaps_at(c, gap_key);
        spend(budget, gaps.len()).map_err(too_large)?;
        let stop = make_stop(cc, c, &env.codes[i], gaps, text).map_err(too_large)?;
        if let Some(s) = &split {
            todo.extend(s.members.iter().rev());
            todo.push(s.end);
        }
        todo.extend(cc.next);
        controls_used.push(i);
        raw.push(RawNode {
            cc: id,
            control_id: c.id,
            stop,
            next: cc.next,
            split,
        });
    }
    let (nodes, splits) = link(raw)?;

    let used: HashSet<i64> = nodes.iter().map(|n| n.control_id).collect();
    let mut keys: Vec<(i64, i64)> = env
        .legs
        .keys()
        .filter(|(a, b)| used.contains(a) && used.contains(b))
        .copied()
        .collect();
    keys.sort_unstable();
    let ends: HashMap<i64, LegEnd> = controls_used
        .iter()
        .map(|&i| (env.controls[i].id, leg_end(&env.controls[i])))
        .collect();
    let mut legs = HashMap::new();
    for key in keys {
        let spec = env.legs[&key].spec();
        spend(budget, spec.bends.len() + spec.gaps.len()).map_err(too_large)?;
        legs.insert(key, spec);
    }
    Ok(VariationCourse {
        id: u32::try_from(pc.id).ok(),
        name: pc.name.clone(),
        index: at,
        print_scale_hint: pc.print_scale.and_then(scale),
        kind: pc.kind,
        climb_m: pc.climb,
        length_m: pc.length,
        secondary_title: pc
            .secondary_title
            .as_deref()
            .map(|t| text.copy(t))
            .transpose()
            .map_err(too_large)?,
        load: pc.load,
        hide_from_reports: pc.hide_from_reports,
        first_control_number: pc.first_number,
        score_column: pc.score_column,
        course_obj_ratio: Some(ratio),
        nodes,
        splits,
        legs,
        ends,
    })
}

impl Handler for State {
    fn begin(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        if self.stack.len() >= MAX_XML_DEPTH {
            return Err(CourseError::Limit(format!(
                "nesting too deep: more than {MAX_XML_DEPTH} levels of elements"
            )));
        }
        let name = local(e);
        self.text.clear();
        let known = match (self.stack.last(), self.known.last()) {
            (None, _) => {
                if name != ROOT {
                    return Err(CourseError::Xml(format!(
                        "root element is <{name}>, expected <{ROOT}>"
                    )));
                }
                if self.seen_root {
                    return Err(CourseError::Xml(format!("a second <{ROOT}>")));
                }
                self.seen_root = true;
                true
            }
            (Some(parent), Some(true)) => {
                let grand = self
                    .stack
                    .len()
                    .checked_sub(2)
                    .map_or("", |i| &self.stack[i]);
                match known_children(parent, grand) {
                    Some(set) if set.contains(&name.as_str()) => true,
                    Some(_) => {
                        self.notes.add(CourseNote::UnknownElement(name.clone()));
                        false
                    }
                    None => false,
                }
            }
            _ => false,
        };
        if known {
            self.open(e, &name)?;
        }
        self.stack.push(name);
        self.known.push(known);
        Ok(())
    }

    fn end(&mut self) -> Result<(), CourseError> {
        let (Some(name), Some(known)) = (self.stack.pop(), self.known.pop()) else {
            return Err(CourseError::Xml("unbalanced end tag".into()));
        };
        let text = std::mem::take(&mut self.text);
        if known {
            if self.keep_extras || self.keep_texts {
                self.raw.clone_from(&text);
            }
            self.close(&name, text.trim())?;
        }
        Ok(())
    }

    fn text(&mut self, s: &str) {
        self.text.push_str(s);
    }
}

impl State {
    fn parent(&self) -> &str {
        self.stack.last().map_or("", String::as_str)
    }

    /// The look of a `course-appearance` element (only read when the caller wants it).
    fn appearance_of(&self, e: &BytesStart<'_>) -> Result<Appearance, CourseError> {
        let f = |n: &str| float(e, n, "course-appearance");
        let a = Appearance {
            circle_size_ratio: f("control-circle-size-ratio")?,
            line_width_ratio: f("line-width-ratio")?,
            center_dot_mm: f("center-dot-diameter")?,
            number_size_ratio: f("number-size-ratio")?,
            number_bold: opt_bool(e, "number-bold", "course-appearance")?,
            number_font: attr(e, "number-font")?
                .map(|v| bounded(v.trim(), MAX_NAME_LEN, "number font"))
                .transpose()?,
            number_outline_mm: f("number-outline-width")?,
            auto_leg_gap_mm: f("auto-leg-gap-size")?,
            scale_sizes: attr(e, "scale-sizes")?.map(|_| self.item_scaling),
            blend: match opt_bool(e, "blend-purple", "course-appearance")? {
                None => None,
                Some(false) => Some(PurpleBlend::Off),
                Some(true) => Some(match attr(e, "blend-style")?.as_deref().map(str::trim) {
                    Some("layer") => PurpleBlend::Layer {
                        map_layer: int(e, "lower-purple-layer", "course-appearance")?
                            .and_then(|n| i32::try_from(n).ok())
                            .unwrap_or(0),
                    },
                    _ => PurpleBlend::Blend,
                }),
            },
            purple_cmyk: match (
                f("purple-cyan")?,
                f("purple-magenta")?,
                f("purple-yellow")?,
                f("purple-black")?,
            ) {
                (Some(c), Some(m), Some(y), Some(k)) => Some([c, m, y, k]),
                _ => None,
            },
            ..Appearance::default()
        };
        Ok(a)
    }

    fn open_symbol(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        self.symbol_count += 1;
        if self.symbol_count > MAX_SYMBOL_TEXTS {
            return Err(CourseError::Limit(format!(
                "more than {MAX_SYMBOL_TEXTS} custom symbol texts"
            )));
        }
        self.symbol = Some(CustomSymbol {
            iof_ref: bounded(
                attr(e, "iof-2004-ref")?.unwrap_or_default().trim(),
                MAX_CODE_LEN,
                "custom symbol",
            )?,
            show_key: boolean(e, "show-key", "custom-symbol-text")?,
            texts: Vec::new(),
        });
        Ok(())
    }

    fn open_symbol_text(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        self.symbol_count += 1;
        if self.symbol_count > MAX_SYMBOL_TEXTS {
            return Err(CourseError::Limit(format!(
                "more than {MAX_SYMBOL_TEXTS} custom symbol texts"
            )));
        }
        let name = |n: &str| -> Result<String, CourseError> {
            bounded(
                attr(e, n)?.unwrap_or_default().trim(),
                MAX_NAME_LEN,
                "symbol text attribute",
            )
        };
        self.symbol_text = Some(SymbolText {
            lang: bounded(
                attr(e, "lang")?.unwrap_or_default().trim(),
                MAX_STANDARD_LEN,
                "symbol text language",
            )?,
            plural: boolean(e, "plural", "text")?,
            gender: name("gender")?,
            case: name("case")?,
            modified_case: name("modified-case")?,
            text: String::new(),
        });
        Ok(())
    }

    fn open_course_appearance(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        self.item_scaling = match attr(e, "scale-sizes")?.as_deref().map(str::trim) {
            Some("RelativeToMap") => ItemScaling::RelativeToMap,
            Some("RelativeTo15000") => ItemScaling::RelativeTo15000,
            _ => ItemScaling::None,
        };
        self.gaps_scaled = boolean(e, "scale-sizes-circle-gaps", "course-appearance")?;
        if self.keep_extras {
            let a = self.appearance_of(e)?;
            let keep = self.extras.appearance.take().unwrap_or_default();
            self.extras.appearance = Some(Appearance {
                descriptions_purple: keep.descriptions_purple,
                ocad_overprint: keep.ocad_overprint,
                ..a
            });
        }
        if self.appearance.is_some() {
            self.appearance = Some(self.appearance_of(e).map(Some));
        }
        Ok(())
    }

    fn open_control(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        if self.controls.len() >= MAX_CONTROLS {
            return Err(CourseError::Limit(format!(
                "more than {MAX_CONTROLS} controls"
            )));
        }
        let id = need_int(e, "id", "control")?;
        let kind_text = attr(e, "kind")?.unwrap_or_default();
        let kind = match kind_text.trim() {
            "normal" => PKind::Normal,
            "start" => PKind::Start,
            "map-issue" => PKind::MapIssue,
            "finish" => PKind::Finish,
            "crossing-point" => PKind::CrossingPoint,
            "map-exchange" => PKind::MapExchange,
            other => {
                self.notes
                    .add(CourseNote::UnknownElement(format!("control kind {other}")));
                PKind::Normal
            }
        };
        let mut gaps = HashMap::new();
        if let Some(g) = attr(e, "gaps")?
            && !g.trim().is_empty()
        {
            gaps.insert(0, bit_gaps(&g)?);
        }
        self.control = Some(PControl {
            id,
            kind,
            code: None,
            position: None,
            columns: Default::default(),
            column_f_text: None,
            has_description: false,
            gaps,
            extras: ControlExtras {
                map_issue: (kind == PKind::MapIssue).then(|| {
                    match attr(e, "map-issue-location")
                        .ok()
                        .flatten()
                        .as_deref()
                        .map(str::trim)
                    {
                        Some("middle") => MapIssueAt::Middle,
                        Some("end") => MapIssueAt::End,
                        _ => MapIssueAt::Beginning,
                    }
                }),
                ..ControlExtras::default()
            },
            punch_size: 0,
        });
        Ok(())
    }

    fn open_course(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        if self.courses.len() >= MAX_COURSES {
            return Err(CourseError::Limit(format!(
                "more than {MAX_COURSES} courses"
            )));
        }
        let id = need_int(e, "id", "course")?;
        let kind = match attr(e, "kind")?.as_deref().map(str::trim) {
            Some("normal") => CourseKind::Normal,
            Some("score") => CourseKind::Score,
            other => {
                self.notes.add(CourseNote::UnknownElement(format!(
                    "course kind {}",
                    other.unwrap_or("")
                )));
                CourseKind::Normal
            }
        };
        self.course = Some(PCourse {
            id,
            name: String::new(),
            kind,
            order: int(e, "order", "course")?.unwrap_or(0),
            first: None,
            print_scale: None,
            climb: None,
            length: None,
            secondary_title: None,
            load: None,
            hide_from_reports: false,
            first_number: 1,
            score_column: ScoreColumn::A,
            description_kind: DescriptionKind::Symbols,
        });
        Ok(())
    }

    fn open_course_options(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        let print_scale = float(e, "print-scale", "options")?;
        let climb = float(e, "climb", "options")?.filter(|v| *v >= 0.0);
        let length = float(e, "course-length", "options")?.filter(|v| *v > 0.0);
        // A negative load means none set (`Course.load` is -1 then); a load past `u32` is no load.
        let load = int(e, "load", "options")?.and_then(|n| u32::try_from(n).ok());
        let hide = boolean(e, "hide-from-reports", "options")?;
        let score_column = score_column(attr(e, "score-column")?.as_deref());
        // Purple Pen refuses any other value; a course must not fail over it here.
        let description_kind = match attr(e, "description-kind")?.as_deref().map(str::trim) {
            Some("text") => DescriptionKind::Text,
            Some("symbols-and-text") => DescriptionKind::SymbolsAndText,
            _ => DescriptionKind::Symbols,
        };
        if let Some(c) = self.course.as_mut() {
            if c.kind == CourseKind::Score {
                c.score_column = score_column;
            }
            c.print_scale = print_scale;
            c.climb = climb;
            c.length = length;
            c.load = load;
            c.hide_from_reports = hide;
            c.description_kind = description_kind;
        }
        Ok(())
    }

    /// Notes the part to which the open special object is limited in the course `id`.
    fn limit_special_to_part(&mut self, e: &BytesStart<'_>, id: i64) {
        if !self.keep_parts {
            return;
        }
        let Some(s) = self.special.as_mut() else {
            return;
        };
        let parts = s.parts.entry(id).or_insert_with(|| Some(BTreeSet::new()));
        match part_number(e) {
            Some(n) => {
                if let Some(set) = parts {
                    set.insert(n);
                }
            }
            None => *parts = None,
        }
    }

    fn open_part_options(&mut self, e: &BytesStart<'_>) {
        if !self.keep_parts {
            return;
        }
        // Lenient: `read_ppen` does not look at this element, so it must not fail a file.
        let shown = attr(e, "show-finish")
            .ok()
            .flatten()
            .is_some_and(|v| matches!(v.trim(), "true" | "1"));
        let id = self.course.as_ref().and_then(|c| u32::try_from(c.id).ok());
        let (Some(id), Some(part)) = (id, part_number(e)) else {
            return;
        };
        // The last options of a part count, as in Purple Pen.
        let show_finish = &mut self.part_data.show_finish;
        if shown {
            show_finish.entry(id).or_default().insert(part);
        } else if let Some(parts) = show_finish.get_mut(&id) {
            parts.remove(&part);
            if parts.is_empty() {
                show_finish.remove(&id);
            }
        }
    }

    fn open_course_first(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        let first = need_int(e, "course-control", "first")?;
        // Purple Pen refuses a first control number below 1 (`Course.Validate`).
        let number = match int(e, "control-number", "first")? {
            None => 1,
            Some(n) => u32::try_from(n).ok().filter(|n| *n >= 1).ok_or_else(|| {
                CourseError::Xml(format!(
                    "first/@control-number {n} is not a positive number"
                ))
            })?,
        };
        if let Some(c) = self.course.as_mut() {
            c.first = Some(first);
            c.first_number = number;
        }
        Ok(())
    }

    fn open_punch_pattern(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        let size = need_int(e, "size", "punch-pattern")?;
        if !(1..=i64::from(MAX_PUNCH_SIZE)).contains(&size) {
            return Err(CourseError::Xml(format!(
                "punch pattern size {size} is not between 1 and {MAX_PUNCH_SIZE}"
            )));
        }
        if let Some(c) = self.control.as_mut() {
            c.punch_size = size as usize;
        }
        Ok(())
    }

    fn open_descriptions(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        let lang = attr(e, "lang")?
            .map(|v| bounded(v.trim(), MAX_STANDARD_LEN, "description language"))
            .transpose()?
            .filter(|v| !v.is_empty());
        self.extras.description_lang = lang;
        if let Some(color) = attr(e, "color")? {
            let a = self
                .extras
                .appearance
                .get_or_insert_with(Appearance::default);
            a.descriptions_purple = Some(color.trim().eq_ignore_ascii_case("purple"));
        }
        Ok(())
    }

    fn open(&mut self, e: &BytesStart<'_>, name: &str) -> Result<(), CourseError> {
        let parent = self.parent().to_string();
        match (parent.as_str(), name) {
            ("event", "map") => {
                self.map_scale = float(e, "scale", "map")?;
            }
            ("event", "standards") => {
                self.standard = attr(e, "description")?
                    .map(|s| bounded(s.trim(), MAX_STANDARD_LEN, "description standard"))
                    .transpose()?;
            }
            ("event", "course-appearance") => self.open_course_appearance(e)?,
            ("event", "descriptions") if self.keep_extras => self.open_descriptions(e)?,
            ("event", "ocad") if self.keep_extras => {
                let overprint = opt_bool(e, "overprint-colors", "ocad")?;
                let a = self
                    .extras
                    .appearance
                    .get_or_insert_with(Appearance::default);
                a.ocad_overprint = overprint;
            }
            ("event", "punch-card") if self.keep_extras => {
                let n = |name: &str| {
                    int(e, name, "punch-card").map(|v| v.and_then(|n| u32::try_from(n).ok()))
                };
                self.extras.punch_card = Some(PunchCard {
                    rows: n("rows")?,
                    columns: n("columns")?,
                    left_to_right: opt_bool(e, "left-to-right", "punch-card")?,
                    top_to_bottom: opt_bool(e, "top-to-bottom", "punch-card")?,
                });
            }
            ("event", "custom-symbol-text") if self.keep_texts => self.open_symbol(e)?,
            ("custom-symbol-text", "text") if self.keep_texts => self.open_symbol_text(e)?,
            ("control", "punch-pattern") if self.keep_extras => self.open_punch_pattern(e)?,
            ("control" | "course-control", "description-text-line") if self.keep_texts => {
                self.line_before = match attr(e, "location")?.as_deref().map(str::trim) {
                    Some("before") => Some(true),
                    Some("after") => Some(false),
                    _ => None,
                };
            }
            (ROOT, "control") => self.open_control(e)?,
            ("control", "location") => {
                let p = point(e, "location")?;
                if let Some(c) = self.control.as_mut() {
                    c.position = Some(p);
                }
            }
            ("control", "description") => {
                let b = attr(e, "box")?.unwrap_or_default();
                let r = attr(e, "iof-2004-ref")?;
                self.desc = Some((b.trim().to_string(), r.map(|s| s.trim().to_string())));
            }
            ("control", "gaps" | "circle-gaps") => {
                self.gap_scale = int(e, "scale", name)?.unwrap_or(0);
            }
            (ROOT, "course") => self.open_course(e)?,
            ("course", "first") => self.open_course_first(e)?,
            ("course", "labels") => {
                // Purple Pen labels a normal course by sequence number and a score course by code; the
                // overprint always prints sequence numbers.
                let default = match self.course.as_ref().map(|c| c.kind) {
                    Some(CourseKind::Score) => "code",
                    _ => "sequence",
                };
                if attr(e, "label-kind")?
                    .as_deref()
                    .is_some_and(|k| k.trim() != default)
                {
                    self.notes
                        .add(CourseNote::UnknownElement("course:label-kind".into()));
                }
            }
            ("course", "options") => self.open_course_options(e)?,
            ("course", "part-options") => self.open_part_options(e),
            (ROOT, "course-control") => {
                if self.cc_count >= MAX_COURSE_CONTROLS {
                    return Err(CourseError::Limit(format!(
                        "more than {MAX_COURSE_CONTROLS} course controls"
                    )));
                }
                self.cc_count += 1;
                let id = need_int(e, "id", "course-control")?;
                let kind = attr(e, "variation")?
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty());
                let split = kind.map(|kind| PSplit {
                    kind: Some(kind),
                    // Lenient on purpose: a bad end is a refused course, not a failed file.
                    end: attr(e, "variation-end")
                        .ok()
                        .flatten()
                        .and_then(|v| v.trim().parse().ok()),
                    ..PSplit::default()
                });
                // 0 is Purple Pen's "no points"; a negative value is no score either.
                let points = int(e, "points", "course-control")?
                    .and_then(|p| u32::try_from(p).ok())
                    .filter(|p| *p != 0);
                self.cc = Some((
                    id,
                    PCc {
                        control: need_int(e, "control", "course-control")?,
                        next: None,
                        split,
                        map_exchange: boolean(e, "map-exchange", "course-control")?,
                        map_flip: boolean(e, "map-flip", "course-control")?,
                        points,
                        number_at: None,
                        lines: StopExtras::default(),
                    },
                ));
            }
            ("course-control", "next") => {
                let next = need_int(e, "course-control", "next")?;
                if let Some((_, c)) = self.cc.as_mut() {
                    c.next = Some(next);
                }
            }
            ("course-control", "variation") => {
                let member = attr(e, "course-control")
                    .ok()
                    .flatten()
                    .and_then(|v| v.trim().parse::<i64>().ok());
                if let Some((_, c)) = self.cc.as_mut() {
                    let split = c.split.get_or_insert_with(PSplit::default);
                    match member {
                        // A loop of the most branches lists its exit and that many bodies; one entry more overflows.
                        _ if split.members.len() > MAX_BRANCH_LETTERS => split.overflow = true,
                        Some(m) => split.members.push(m),
                        None => split.bad_entry = true,
                    }
                }
            }
            ("course-control", "number-location") => {
                let p = point(e, "number-location")?;
                if let Some((_, c)) = self.cc.as_mut() {
                    c.number_at = Some(Offset {
                        dx_mm: p.x_mm,
                        dy_mm: p.y_mm,
                    });
                }
            }
            (ROOT, "leg") => {
                if self.leg_count >= MAX_COURSE_CONTROLS {
                    return Err(CourseError::Limit(format!(
                        "more than {MAX_COURSE_CONTROLS} legs"
                    )));
                }
                self.leg_count += 1;
                self.leg = Some(PLeg {
                    start: need_int(e, "start-control", "leg")?,
                    end: need_int(e, "end-control", "leg")?,
                    ..PLeg::default()
                });
            }
            ("leg", "flagging") => {
                let kind = attr(e, "kind")?.unwrap_or_default();
                let at = match (float(e, "x", "flagging")?, float(e, "y", "flagging")?) {
                    (Some(x_mm), Some(y_mm)) => Some(RawPoint { x_mm, y_mm }),
                    _ => None,
                };
                if let Some(l) = self.leg.as_mut() {
                    l.flagging = Some(kind.trim().to_string());
                    l.flag_at = at;
                }
            }
            ("bends", "location") => {
                let p = point(e, "location")?;
                if let Some(l) = self.leg.as_mut() {
                    if l.bends.len() >= MAX_POINTS_PER_PATH {
                        return Err(too_many_points());
                    }
                    l.bends.push(p);
                }
            }
            ("gaps", "gap") => {
                let start = float(e, "start", "gap")?.unwrap_or(0.0);
                let length = float(e, "length", "gap")?.unwrap_or(0.0);
                if let Some(l) = self.leg.as_mut() {
                    if l.gaps.len() >= MAX_POINTS_PER_PATH {
                        return Err(too_many_points());
                    }
                    l.gaps.push((start, start + length));
                }
            }
            (ROOT, "special-object") => {
                if self.specials.len() >= MAX_SPECIALS {
                    return Err(CourseError::Limit(format!(
                        "more than {MAX_SPECIALS} special objects"
                    )));
                }
                self.special = Some(PSpecial {
                    id: attr(e, "id")?
                        .and_then(|v| v.trim().parse::<i64>().ok())
                        .and_then(|v| u32::try_from(v).ok()),
                    kind: attr(e, "kind")?.unwrap_or_default().trim().to_string(),
                    locations: Vec::new(),
                    all: true,
                    courses: Vec::new(),
                    course_set: HashSet::new(),
                    text: String::new(),
                    font_height: None,
                    font_name: None,
                    bold: false,
                    italic: false,
                    appearance: None,
                    orientation: float(e, "orientation", "special-object")?,
                    stretch: float(e, "stretch", "special-object")?,
                    image_format: String::new(),
                    image_data: String::new(),
                    parts: HashMap::new(),
                });
            }
            ("special-object", "location") => {
                let p = point(e, "location")?;
                if let Some(s) = self.special.as_mut() {
                    if s.locations.len() >= MAX_POINTS_PER_PATH {
                        return Err(too_many_points());
                    }
                    s.locations.push(p);
                }
            }
            ("special-object", "font") => {
                let h = float(e, "height", "font")?.filter(|v| *v > 0.0);
                let name = attr(e, "name")?.filter(|n| !n.is_empty());
                let (bold, italic) = (boolean(e, "bold", "font")?, boolean(e, "italic", "font")?);
                if let Some(s) = self.special.as_mut() {
                    s.font_height = h;
                    s.font_name = name.map(|n| n.chars().take(MAX_NAME_LEN).collect());
                    s.bold = bold;
                    s.italic = italic;
                }
            }
            ("special-object", "appearance") => {
                let mut a = PAppearance {
                    width: float(e, "line-width", "appearance")?,
                    gap: float(e, "gap-size", "appearance")?,
                    dash: float(e, "dash-size", "appearance")?,
                    columns: int(e, "columns", "appearance")?.and_then(|c| u32::try_from(c).ok()),
                    corner_radius: float(e, "corner-radius", "appearance")?,
                    ..PAppearance::default()
                };
                if let Some(c) = attr(e, "color")? {
                    a.color = special_color(&c);
                    if a.color.is_none() {
                        a.unknown = Some("special:appearance colour");
                    }
                }
                a.line_kind = match attr(e, "line-kind")?.as_deref().map(str::trim) {
                    Some("double") => Some(LineKind::Double),
                    Some("dashed") => Some(LineKind::Dashed),
                    _ => Some(LineKind::Single),
                };
                if let Some(s) = self.special.as_mut() {
                    s.appearance = Some(a);
                }
            }
            ("special-object", "image-data") => {
                let format = attr(e, "format")?.unwrap_or_default();
                if let Some(s) = self.special.as_mut() {
                    s.image_format = format.chars().take(MAX_STANDARD_LEN).collect();
                }
            }
            ("special-object", "courses") => {
                let all = boolean(e, "all", "courses")?;
                if let Some(s) = self.special.as_mut() {
                    s.all = all;
                }
            }
            ("courses", "course") => {
                let id = need_int(e, "course", "course")?;
                if let Some(s) = self.special.as_mut()
                    && s.course_set.insert(id)
                {
                    if s.courses.len() >= MAX_COURSES {
                        return Err(CourseError::Limit(format!(
                            "more than {MAX_COURSES} courses for one special object"
                        )));
                    }
                    s.courses.push(id);
                }
                self.limit_special_to_part(e, id);
            }
            _ => {}
        }
        Ok(())
    }

    fn close(&mut self, name: &str, text: &str) -> Result<(), CourseError> {
        let parent = self.parent().to_string();
        let missing = |what: &str| CourseError::Xml(format!("<{what}> closed but not open"));
        match (parent.as_str(), name) {
            ("event", "title") => self.title = Some(text.to_string()),
            ("control", "code") => {
                if let Some(c) = self.control.as_mut() {
                    c.code = Some(bounded(text, MAX_CODE_LEN, "control code")?);
                }
            }
            ("control", "description") => {
                let (b, r) = self.desc.take().ok_or_else(|| missing("description"))?;
                let column = match b.as_str() {
                    "all" | "C" => Some(0),
                    "D" => Some(1),
                    "E" => Some(2),
                    "F" => Some(3),
                    "G" => Some(4),
                    "H" => Some(5),
                    other => {
                        self.notes.add(CourseNote::UnknownElement(format!(
                            "description box {other}"
                        )));
                        None
                    }
                };
                if let (Some(i), Some(c)) = (column, self.control.as_mut()) {
                    c.has_description = true;
                    if r.is_some() {
                        c.columns[i] = r;
                    }
                    if i == 3 && b == "F" && !text.is_empty() {
                        c.column_f_text = Some(text.to_string());
                    }
                }
            }
            ("custom-symbol-text", "text") if self.keep_texts => {
                let t = extra_text(&self.raw, "symbol text")?;
                if let (Some(mut st), Some(sym)) = (self.symbol_text.take(), self.symbol.as_mut()) {
                    st.text = t;
                    sym.texts.push(st);
                }
            }
            ("event", "custom-symbol-text") if self.keep_texts => {
                if let Some(mut sym) = self.symbol.take() {
                    // An older file has the text right inside the element, in English. The one of a look (8.x) has
                    // no placeholder for the feature, so it gets one, as in Purple Pen.
                    if sym.texts.is_empty() && !text.is_empty() {
                        let mut own = extra_text(text, "symbol text")?;
                        if sym.iof_ref.starts_with("8.") {
                            own.push_str(" {0}");
                        }
                        sym.texts.push(SymbolText {
                            lang: "en".into(),
                            plural: false,
                            gender: String::new(),
                            case: String::new(),
                            modified_case: String::new(),
                            text: own,
                        });
                    }
                    self.extras
                        .symbol_texts
                        .get_or_insert_with(Vec::new)
                        .push(sym);
                }
            }
            ("control", "punch-pattern") if self.keep_extras => {
                let size = self.control.as_ref().map_or(0, |c| c.punch_size);
                let dots: Vec<bool> = self
                    .raw
                    .chars()
                    .filter(|c| matches!(c, '0' | '1'))
                    .map(|c| c == '1')
                    .take(size * size)
                    .collect();
                if dots.len() < size * size {
                    return Err(CourseError::Xml(format!(
                        "punch pattern of size {size} has only {} of {} dots",
                        dots.len(),
                        size * size
                    )));
                }
                if let Some(c) = self.control.as_mut() {
                    c.extras.punch = Some(PunchPattern {
                        size: size as u8,
                        dots,
                    });
                }
            }
            ("control", "description-text") if self.keep_texts => {
                let t = extra_text(&self.raw, "description text")?;
                if let Some(c) = self.control.as_mut() {
                    c.extras.description_text = Some(t);
                }
            }
            ("control", "description-text-line") if self.keep_texts => {
                let t = extra_text(&self.raw, "description text line")?;
                if let (Some(before), Some(c)) = (self.line_before.take(), self.control.as_mut()) {
                    if before {
                        c.extras.text_before = Some(t);
                    } else {
                        c.extras.text_after = Some(t);
                    }
                }
            }
            ("course-control", "description-text-line") if self.keep_texts => {
                let t = extra_text(&self.raw, "description text line")?;
                if let (Some(before), Some((_, c))) = (self.line_before.take(), self.cc.as_mut()) {
                    if before {
                        c.lines.text_before = Some(t);
                    } else {
                        c.lines.text_after = Some(t);
                    }
                }
            }
            ("control", "gaps" | "circle-gaps") => {
                let scale = self.gap_scale;
                if let Some(c) = self.control.as_mut()
                    && !text.is_empty()
                {
                    let new_style = text.contains(':');
                    let gaps = if new_style {
                        Some(decode_gaps(text)?)
                    } else if name == "gaps" && !c.gaps.contains_key(&scale) {
                        Some(bit_gaps(text)?)
                    } else {
                        None
                    };
                    if let Some(g) = gaps {
                        if c.gaps.len() >= MAX_GAP_SCALES && !c.gaps.contains_key(&scale) {
                            return Err(CourseError::Limit(format!(
                                "circle gaps for more than {MAX_GAP_SCALES} scales at one control"
                            )));
                        }
                        c.gaps.insert(scale, g);
                    }
                }
            }
            (ROOT, "control") => {
                let c = self.control.take().ok_or_else(|| missing("control"))?;
                if !self.control_ids.insert(c.id) {
                    return Err(CourseError::Xml(format!(
                        "control id {} is defined twice",
                        c.id
                    )));
                }
                self.controls.push(c);
            }
            ("course", "name") => {
                if let Some(c) = self.course.as_mut() {
                    c.name = bounded(text, MAX_NAME_LEN, "course name")?;
                }
            }
            ("course", "secondary-title") => {
                if let Some(c) = self.course.as_mut() {
                    c.secondary_title = Some(bounded(text, MAX_NAME_LEN, "secondary title")?);
                }
            }
            (ROOT, "course") => {
                let c = self.course.take().ok_or_else(|| missing("course"))?;
                if !self.course_ids.insert(c.id) {
                    return Err(CourseError::Xml(format!(
                        "course id {} is defined twice",
                        c.id
                    )));
                }
                self.courses.push(c);
            }
            (ROOT, "course-control") => {
                let (id, c) = self.cc.take().ok_or_else(|| missing("course-control"))?;
                if self.ccs.insert(id, c).is_some() {
                    return Err(CourseError::Xml(format!(
                        "course-control id {id} is defined twice"
                    )));
                }
            }
            (ROOT, "leg") => {
                let l = self.leg.take().ok_or_else(|| missing("leg"))?;
                // Purple Pen uses the first leg of a pair.
                self.legs.entry((l.start, l.end)).or_insert(l);
            }
            ("special-object", "text") => {
                if let Some(s) = self.special.as_mut() {
                    s.text = text.to_string();
                }
            }
            ("special-object", "image-data") => {
                if let Some(s) = self.special.as_mut() {
                    s.image_data = text.split_whitespace().collect();
                }
            }
            (ROOT, "special-object") => {
                let s = self
                    .special
                    .take()
                    .ok_or_else(|| missing("special-object"))?;
                if s.locations.is_empty() {
                    return Err(CourseError::Xml(format!(
                        "special object {:?} has no location",
                        s.kind
                    )));
                }
                self.specials.push(s);
            }
            _ => {}
        }
        Ok(())
    }

    /// What `EventDB.FixControlPointGaps` needs to know, so that a lookup gives the gaps Purple Pen would
    /// have after its load-time fixes without copying any entry.
    fn gap_rules(&self) -> GapRules {
        let map_key = self.map_scale.map_or(0, |s| s.round() as i64);
        let course_keys: HashSet<i64> = self
            .courses
            .iter()
            .map(|c| c.print_scale.unwrap_or(DEFAULT_PRINT_SCALE).round() as i64)
            .collect();
        let copy_to = match self.item_scaling {
            _ if self.gaps_scaled => None,
            ItemScaling::None => None,
            ItemScaling::RelativeToMap => Some(map_key),
            ItemScaling::RelativeTo15000 => Some(15000),
        };
        GapRules {
            map_key,
            max_old_key: course_keys
                .iter()
                .copied()
                .chain([map_key])
                .max()
                .unwrap_or(map_key),
            course_keys,
            copy_to,
        }
    }

    fn course_obj_ratio(&self, course: &PCourse) -> f64 {
        course_obj_ratio(self.item_scaling, self.map_scale, course.print_scale)
    }

    fn gap_key(&self, course: &PCourse) -> i64 {
        gap_key(self.item_scaling, self.map_scale, course.print_scale)
    }

    fn finish(self) -> Result<(RawEvent, Variations), CourseError> {
        self.finish_styled()
            .map(|(event, variations, _)| (event, variations))
    }

    fn finish_styled(self) -> Result<(RawEvent, Variations, SpecialStyles), CourseError> {
        self.finish_full()
            .map(|(event, variations, styles, _)| (event, variations, styles))
    }

    /// The code of every control: a normal control's own code, else the code Purple Pen's IOF XML export gives it.
    fn codes(&self) -> Result<Vec<String>, CourseError> {
        let mut used: HashSet<String> = HashSet::new();
        for c in &self.controls {
            if c.kind == PKind::Normal
                && let Some(code) = c.code.as_ref().filter(|s| !s.is_empty())
                && !used.insert(code.clone())
            {
                return Err(CourseError::Xml(format!(
                    "control code {code} is defined twice"
                )));
            }
        }
        let mut counters: HashMap<&'static str, u32> = HashMap::new();
        let mut codes: Vec<String> = Vec::with_capacity(self.controls.len());
        for c in &self.controls {
            let own = c
                .code
                .as_ref()
                .filter(|s| c.kind == PKind::Normal && !s.is_empty());
            let code = match own {
                Some(code) => code.clone(),
                None => {
                    let prefix = match c.kind {
                        PKind::Start => "STA",
                        PKind::MapExchange => "XCHG",
                        PKind::Normal => "CTL",
                        PKind::Finish => "FIN",
                        PKind::CrossingPoint => "CROSS",
                        PKind::MapIssue => "ISSUE",
                    };
                    let n = counters.entry(prefix).or_insert(0);
                    loop {
                        *n += 1;
                        let code = format!("{prefix}{n}");
                        if used.insert(code.clone()) {
                            break code;
                        }
                    }
                }
            };
            codes.push(code);
        }
        Ok(codes)
    }

    /// The texts of the descriptions. Call it on a file the other readers accept: it checks the chains only as
    /// far as it walks them, and a chain that breaks off or runs in a loop ends there.
    fn finish_texts(mut self) -> Result<DescriptionTexts, CourseError> {
        if !self.stack.is_empty() || !self.seen_root {
            return Err(CourseError::Xml("unexpected end of file".into()));
        }
        let mut out = DescriptionTexts {
            symbols: self.extras.symbol_texts.take().unwrap_or_default(),
            ..DescriptionTexts::default()
        };
        for pc in &self.courses {
            let Ok(id) = u32::try_from(pc.id) else {
                continue;
            };
            out.kinds.insert(id, pc.description_kind);
            let mut visits = Vec::new();
            let mut seen = HashSet::new();
            let mut next = pc.first;
            let mut plain = true;
            while let Some((cc_id, cc)) = next.and_then(|n| Some((n, self.ccs.get(&n)?))) {
                if !seen.insert(cc_id) || visits.len() >= MAX_STOPS_PER_COURSE {
                    break;
                }
                plain &= cc.split.is_none();
                visits.push(cc_id);
                next = cc.next;
            }
            if plain {
                out.stops.insert(id, visits);
            }
        }
        let codes = self.codes()?;
        for (c, code) in std::mem::take(&mut self.controls).into_iter().zip(codes) {
            let texts = ControlTexts {
                description: c.extras.description_text,
                before: c.extras.text_before,
                after: c.extras.text_after,
            };
            if texts != ControlTexts::default() {
                out.controls.insert(code, texts);
            }
        }
        out.visits = std::mem::take(&mut self.ccs)
            .into_iter()
            .filter(|(_, cc)| cc.lines != StopExtras::default())
            .map(|(id, cc)| (id, cc.lines))
            .collect();
        Ok(out)
    }

    /// The part data. The special objects are counted as `finish_full` keeps them, so call it on a file the other
    /// readers accept.
    fn finish_parts(self) -> Result<PartData, CourseError> {
        if !self.stack.is_empty() || !self.seen_root {
            return Err(CourseError::Xml("unexpected end of file".into()));
        }
        let names: HashMap<i64, &str> = self
            .courses
            .iter()
            .map(|c| (c.id, c.name.as_str()))
            .collect();
        let mut out = self.part_data;
        let mut text = TextBudget::default();
        let kept = self
            .specials
            .iter()
            .filter(|s| !s.locations.is_empty() && special_read(&s.kind, s.locations.len()));
        for (index, s) in kept.enumerate() {
            if s.all {
                continue;
            }
            // Two courses can have one name; a listing of either without a part lifts the limit.
            let mut by_name: BTreeMap<&str, Option<BTreeSet<u32>>> = BTreeMap::new();
            for id in &s.courses {
                let (Some(name), Some(parts)) = (names.get(id), s.parts.get(id)) else {
                    continue;
                };
                let all = by_name.entry(name).or_insert_with(|| Some(BTreeSet::new()));
                match (all.as_mut(), parts) {
                    (Some(all), Some(parts)) => all.extend(parts),
                    _ => *all = None,
                }
            }
            for (name, parts) in by_name {
                if let Some(parts) = parts {
                    out.specials
                        .entry(index)
                        .or_default()
                        .insert(text.copy(name)?, parts);
                }
            }
        }
        Ok(out)
    }

    fn finish_full(
        mut self,
    ) -> Result<(RawEvent, Variations, SpecialStyles, PpenExtras), CourseError> {
        if !self.stack.is_empty() || !self.seen_root {
            return Err(CourseError::Xml("unexpected end of file".into()));
        }
        let rules = self.gap_rules();
        if let Some(c) = self.controls.iter().find(|c| c.gaps.len() > MAX_GAP_SCALES) {
            return Err(CourseError::Limit(format!(
                "circle gaps for more than {MAX_GAP_SCALES} scales at control id {}",
                c.id
            )));
        }
        let mut budget = MAX_TOTAL_POINTS;
        let standard = self.standard.clone().unwrap_or_else(|| "2004".into());

        let codes = self.codes()?;
        let index: HashMap<i64, usize> = self
            .controls
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id, i))
            .collect();

        // Courses, in Purple Pen's order; an order of 0 (older files) sorts last.
        let mut order: Vec<usize> = (0..self.courses.len()).collect();
        order.sort_by_key(|&i| {
            let o = self.courses[i].order;
            if o <= 0 { i64::MAX } else { o }
        });
        let names: HashMap<i64, String> = self
            .courses
            .iter()
            .map(|c| (c.id, c.name.clone()))
            .collect();
        let mut text = TextBudget::default();
        let mut extras = PpenExtras::default();
        let mut courses = Vec::new();
        // The variation courses have a budget and a text budget of their own: they never change what
        // `read_ppen` reads, whatever they hold.
        let mut variation_courses = Variations::default();
        let mut variation_text = TextBudget::default();
        let mut variation_budget = MAX_TOTAL_POINTS;
        for &ci in &order {
            let pc = &self.courses[ci];
            // First the chain alone, so that a variation course is skipped before anything is copied.
            let mut chain: Vec<(&PCc, usize)> = Vec::new();
            let mut seen = HashSet::new();
            let mut variations = false;
            let mut next = pc.first;
            while let Some(id) = next {
                if !seen.insert(id) {
                    return Err(CourseError::Xml(format!(
                        "the controls of course {} run in a loop",
                        pc.name
                    )));
                }
                if chain.len() >= MAX_STOPS_PER_COURSE {
                    return Err(CourseError::Limit(format!(
                        "more than {MAX_STOPS_PER_COURSE} stops in a course"
                    )));
                }
                let cc = self.ccs.get(&id).ok_or_else(|| {
                    CourseError::Xml(format!(
                        "course {} uses course-control {id}, which is not defined",
                        pc.name
                    ))
                })?;
                if cc.split.is_some() {
                    // A fork or loop: the `next` links of its branches lead back into the chain, so the
                    // walk stops here (QueryEvent.EnumCourseControlsAndSplitStartsToJoin follows them).
                    variations = true;
                    break;
                }
                let &i = index.get(&cc.control).ok_or_else(|| {
                    CourseError::Xml(format!(
                        "course {} uses control id {}, which is not defined",
                        pc.name, cc.control
                    ))
                })?;
                if self.controls[i].position.is_none() {
                    return Err(CourseError::Xml(format!(
                        "control {} has no location",
                        codes[i]
                    )));
                }
                chain.push((cc, i));
                next = cc.next;
            }
            if variations {
                // A course left out must always be named, also after the list was cut short.
                self.notes
                    .add_final(CourseNote::Variations(text.copy(&pc.name)?));
                if self.keep_variations {
                    let env = Env {
                        controls: &self.controls,
                        codes: &codes,
                        position: &index,
                        ccs: &self.ccs,
                        legs: &self.legs,
                        rules: &rules,
                    };
                    let place = (courses.len(), self.gap_key(pc), self.course_obj_ratio(pc));
                    match build_variation_course(
                        &env,
                        pc,
                        place,
                        &mut variation_text,
                        &mut variation_budget,
                    ) {
                        Ok(v) => variation_courses.courses.push(v),
                        Err(error) => variation_courses.refused.push(RefusedCourse {
                            name: pc.name.clone(),
                            index: place.0,
                            print_scale_hint: pc.print_scale.and_then(scale),
                            error,
                        }),
                    }
                }
                continue;
            }
            if self.keep_extras {
                for (si, (cc, _)) in chain.iter().enumerate() {
                    if cc.lines != StopExtras::default() {
                        extras.stops.insert(
                            (courses.len(), si),
                            StopExtras {
                                text_before: cc
                                    .lines
                                    .text_before
                                    .as_deref()
                                    .map(|t| text.copy(t))
                                    .transpose()?,
                                text_after: cc
                                    .lines
                                    .text_after
                                    .as_deref()
                                    .map(|t| text.copy(t))
                                    .transpose()?,
                            },
                        );
                    }
                }
            }
            let mut stops = Vec::with_capacity(chain.len());
            let mut ids = Vec::with_capacity(chain.len());
            for (cc, i) in chain {
                let c = &self.controls[i];
                let gaps = rules.gaps_at(c, self.gap_key(pc));
                spend(&mut budget, gaps.len())?;
                stops.push(make_stop(cc, c, &codes[i], gaps, &mut text)?);
                ids.push(i);
            }
            let mut legs = Vec::new();
            for w in ids.windows(2) {
                let (a, b) = (&self.controls[w[0]], &self.controls[w[1]]);
                let spec = self.legs.get(&(a.id, b.id)).map(PLeg::spec);
                if let Some(l) = &spec {
                    spend(&mut budget, l.bends.len() + l.gaps.len())?;
                }
                let (leg, partly) = make_leg(leg_end(a), leg_end(b), spec.as_ref());
                if let Some(flagging) = partly {
                    self.notes.add(CourseNote::UnknownElement(format!(
                        "leg flagging {flagging}"
                    )));
                }
                legs.push(leg);
            }
            courses.push(Course {
                id: u32::try_from(pc.id).ok(),
                name: text.copy(&pc.name)?,
                family: None,
                kind: pc.kind,
                legs,
                stops,
                climb_m: pc.climb,
                length_m: pc.length,
                print_scale_hint: pc.print_scale.and_then(scale),
                course_obj_ratio: Some(self.course_obj_ratio(pc)),
                secondary_title: pc
                    .secondary_title
                    .as_deref()
                    .map(|t| text.copy(t))
                    .transpose()?,
                load: pc.load,
                hide_from_reports: pc.hide_from_reports,
                first_control_number: pc.first_number,
                score_column: pc.score_column,
                part: None,
            });
        }

        let mut controls = Vec::with_capacity(self.controls.len());
        let mut any_description = false;
        for (ci, (c, code)) in std::mem::take(&mut self.controls)
            .into_iter()
            .zip(codes)
            .enumerate()
        {
            text.copy(&code)?;
            if self.keep_extras && c.extras != ControlExtras::default() {
                let mut x = c.extras.clone();
                for v in [
                    &mut x.description_text,
                    &mut x.text_before,
                    &mut x.text_after,
                ]
                .into_iter()
                .flatten()
                {
                    *v = text.copy(v)?;
                }
                extras.controls.insert(ci, x);
            }
            let kind = match c.kind {
                PKind::Normal => ControlKind::Control,
                PKind::Start => ControlKind::Start,
                PKind::MapIssue => {
                    self.notes.add(CourseNote::MapIssueAsStart(code.clone()));
                    ControlKind::Start
                }
                PKind::Finish => ControlKind::Finish,
                PKind::CrossingPoint => ControlKind::CrossingPoint,
                PKind::MapExchange => ControlKind::MapExchange,
            };
            any_description |= c.has_description;
            controls.push(Control {
                id: u32::try_from(c.id).ok(),
                code,
                kind,
                position: c.position,
                geo: None,
                description: if c.has_description {
                    Some(Description {
                        columns: c.columns,
                        standard: text.copy(&standard)?,
                        column_f_text: c.column_f_text,
                    })
                } else {
                    None
                },
                map_issue: c.extras.map_issue,
            });
        }

        let mut specials = Vec::new();
        let mut styles = SpecialStyles::default();
        for s in std::mem::take(&mut self.specials) {
            spend(&mut budget, s.locations.len())?;
            if let Some((sp, style)) = self.special(s, &names, &mut text)? {
                match style {
                    Style::Text(t) => {
                        styles.texts.insert(specials.len(), t);
                    }
                    Style::Line(a) => {
                        styles.lines.insert(specials.len(), a);
                    }
                    Style::None => {}
                }
                specials.push(sp);
            }
        }
        if !any_description {
            self.notes.add_final(CourseNote::NoDescriptions);
        }
        let event = CourseEvent {
            controls,
            courses,
            specials,
            source: CourseSource {
                format: SourceFormat::PurplePen,
                event_name: self.title,
                event_date: None,
                organiser: None,
                map_scale: self.map_scale.and_then(scale),
                item_scaling: Some(self.item_scaling),
            },
            notes: self.notes.into_vec(),
        };
        if self.keep_extras {
            let mut e = std::mem::take(&mut self.extras);
            e.description_standard = self.standard.clone();
            if let Some(list) = &mut e.symbol_texts {
                for sym in list {
                    text.copy(&sym.iof_ref)?;
                    for t in &mut sym.texts {
                        t.text = text.copy(&t.text)?;
                    }
                }
            }
            extras.event = e;
        }
        Ok((event, variation_courses, styles, extras))
    }

    /// One special object, or `None` with a note for kinds the model has no variant for.
    fn special(
        &mut self,
        s: PSpecial,
        names: &HashMap<i64, String>,
        text: &mut TextBudget,
    ) -> Result<Option<(Special<RawPoint>, Style)>, CourseError> {
        let Some(first) = s.locations.first().copied() else {
            return Ok(None);
        };
        if let Some(what) = special_unread(&s.kind, s.locations.len()) {
            self.notes.add(CourseNote::UnknownElement(what));
            return Ok(None);
        }
        if let Some(what) = s.appearance.as_ref().and_then(|a| a.unknown) {
            self.notes.add(CourseNote::UnknownElement(what.into()));
        }
        let courses = if s.all {
            CourseFilter::All
        } else {
            let mut ids = HashSet::new();
            let mut only = Vec::new();
            for id in &s.courses {
                if ids.insert(*id)
                    && let Some(n) = names.get(id)
                {
                    only.push(text.copy(n)?);
                }
            }
            CourseFilter::Only(only)
        };
        let mut style = Style::None;
        let special = match s.kind.as_str() {
            "first-aid" => Special::FirstAid {
                id: s.id,
                pt: first,
                courses,
            },
            "water" => Special::Water {
                id: s.id,
                pt: first,
                courses,
            },
            "forbidden-route" => Special::ForbiddenRoute {
                id: s.id,
                path: vec![first],
                courses,
            },
            "boundary" => Special::Boundary {
                id: s.id,
                path: s.locations,
                courses,
            },
            "line" | "rectangle" | "ellipse" => {
                if let Some(a) = &s.appearance {
                    style = Style::Line(LineAppearance {
                        kind: a.line_kind.unwrap_or(LineKind::Single),
                        color: a.color.unwrap_or(SpecialColor::Purple),
                        width_mm: a.width.unwrap_or(0.0),
                        gap_mm: a.gap,
                        dash_mm: a.dash,
                    });
                }
                let second = s.locations.get(1).copied().unwrap_or(first);
                match s.kind.as_str() {
                    "rectangle" => Special::Rectangle {
                        id: s.id,
                        from: first,
                        to: second,
                        corner_radius_mm: s
                            .appearance
                            .as_ref()
                            .and_then(|a| a.corner_radius)
                            .filter(|r| *r >= 0.0)
                            .unwrap_or(0.0),
                        courses,
                    },
                    "ellipse" => Special::Ellipse {
                        id: s.id,
                        from: first,
                        to: second,
                        courses,
                    },
                    _ => Special::Line {
                        id: s.id,
                        path: s.locations,
                        courses,
                    },
                }
            }
            "out-of-bounds" => Special::OutOfBounds {
                id: s.id,
                rings: vec![s.locations],
                courses,
            },
            "dangerous-area" => Special::Dangerous {
                id: s.id,
                rings: vec![s.locations],
                courses,
            },
            "white-out" => {
                // An information note that print shows; the name is from the time white-outs were not drawn.
                self.notes.add(CourseNote::WhiteOutLaterInM4);
                Special::WhiteOut {
                    id: s.id,
                    rings: vec![s.locations],
                    courses,
                }
            }
            "registration-mark" => Special::RegistrationMark {
                id: s.id,
                pt: first,
                courses,
            },
            "optional-crossing-point" => Special::OptionalCrossing {
                id: s.id,
                pt: first,
                orientation_deg: s.orientation.unwrap_or(0.0),
                stretch: s.stretch,
                courses,
            },
            "temporary-construction" => Special::TemporaryConstruction {
                id: s.id,
                rings: vec![s.locations],
                courses,
            },
            "image" => Special::Image {
                id: s.id,
                from: first,
                to: s.locations.get(1).copied().unwrap_or(first),
                format: s.image_format,
                data_base64: text.copy(&s.image_data)?,
                courses,
            },
            "descriptions" => Special::Descriptions {
                id: s.id,
                from: first,
                to: s.locations.get(1).copied().unwrap_or(first),
                columns: s.appearance.and_then(|a| a.columns),
                courses,
            },
            "text" => {
                let second = s.locations.get(1).copied().unwrap_or(first);
                // Without a font height Purple Pen sizes the text, possibly several lines, to fit the box;
                // the box height is only an approximation of the letter height.
                style = Style::Text(TextStyle {
                    font: s.font_name.unwrap_or_else(|| "Arial".into()),
                    bold: s.bold,
                    italic: s.italic,
                    auto_size: s.font_height.is_none(),
                    box_mm: Some((
                        (first.x_mm - second.x_mm).abs(),
                        (first.y_mm - second.y_mm).abs(),
                    )),
                    color: s.appearance.and_then(|a| a.color),
                });
                Special::Text {
                    id: s.id,
                    pt: RawPoint {
                        x_mm: first.x_mm.min(second.x_mm),
                        y_mm: first.y_mm.max(second.y_mm),
                    },
                    text: s.text,
                    size_mm: s
                        .font_height
                        .unwrap_or_else(|| (first.y_mm - second.y_mm).abs()),
                    courses,
                }
            }
            // Every other kind returned above with a note.
            _ => return Ok(None),
        };
        Ok(Some((special, style)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_gaps_match_purple_pen() {
        assert_eq!(bit_gaps(&"1".repeat(32)).unwrap(), vec![]);
        assert_eq!(bit_gaps(&"0".repeat(32)).unwrap(), vec![(-360.0, 0.0)]);
        // Lincoln Park control 31: bits 20-28 clear, next to the angle form 224.4:330.1 of the same file.
        assert_eq!(
            bit_gaps("11100000000011111111111111111111").unwrap(),
            vec![(225.0, 326.25)]
        );
        // A gap across east starts negative.
        assert_eq!(
            bit_gaps("01111111111111111111111111111110").unwrap(),
            vec![(-11.25, 11.25)]
        );
        // Two gaps, sorted.
        assert_eq!(
            bit_gaps("11111111111111110111111111111101").unwrap(),
            vec![(11.25, 22.5), (168.75, 180.0)]
        );
        assert!(bit_gaps("12").is_err());
        assert!(bit_gaps(&"1".repeat(33)).is_err());
    }

    #[test]
    fn decode_gaps_skips_malformed_pairs() {
        assert_eq!(
            decode_gaps("10:20,bad,30:x,40:50:60,-5:5").unwrap(),
            vec![(10.0, 20.0), (-5.0, 5.0)]
        );
    }

    #[test]
    fn simplify_merges_and_wraps() {
        assert_eq!(
            simplify_gaps(vec![
                (350.0, 370.0),
                (30.0, 40.0),
                (35.0, 50.0),
                (20.0, 10.0)
            ]),
            vec![(-10.0, 10.0), (30.0, 50.0)]
        );
    }

    fn event(appearance: &str, control_gaps: &str) -> RawEvent {
        let xml = format!(
            "<course-scribe-event><event id=\"1\"><map kind=\"none\" scale=\"10000\"/>{appearance}</event>\
             <control id=\"1\" kind=\"normal\" {control_gaps}<code>31</code><location x=\"0\" y=\"0\"/></control>\
             <course id=\"1\" kind=\"normal\" order=\"1\"><name>A</name><first course-control=\"1\"/>\
             <options print-scale=\"7500\"/></course>\
             <course id=\"2\" kind=\"normal\" order=\"2\"><name>B</name><first course-control=\"2\"/></course>\
             <course-control id=\"1\" control=\"1\"/><course-control id=\"2\" control=\"1\"/>\
             </course-scribe-event>"
        );
        read_ppen(xml.as_bytes()).unwrap()
    }

    #[test]
    fn old_gaps_attribute_applies_to_every_course_scale() {
        let ev = event("", "gaps=\"01111111111111111111111111111110\">");
        for c in &ev.courses {
            assert_eq!(c.stops[0].circle_gaps, vec![(-11.25, 11.25)], "{}", c.name);
        }
    }

    #[test]
    fn old_gaps_are_a_fallback_not_copied_per_scale() {
        // Old gaps for every scale plus explicit entries up to the limit, and 300 courses at their own print
        // scales: the entries stay as read, and every course finds the old gaps.
        let explicit: String = (1..MAX_GAP_SCALES as i64)
            .map(|k| format!("<circle-gaps scale=\"{}\">1:2</circle-gaps>", 100_000 + k))
            .collect();
        let mut xml = format!(
            "<course-scribe-event><event id=\"1\"><map kind=\"none\" scale=\"10000\"/></event>\
             <control id=\"1\" kind=\"normal\" gaps=\"01111111111111111111111111111110\">\
             <code>31</code><location x=\"0\" y=\"0\"/>{explicit}</control>"
        );
        for i in 0..300 {
            xml.push_str(&format!(
                "<course id=\"{i}\" kind=\"normal\" order=\"{}\"><name>{i}</name>\
                 <first course-control=\"{i}\"/><options print-scale=\"{}\"/></course>\
                 <course-control id=\"{i}\" control=\"1\"/>",
                i + 1,
                1000 + i
            ));
        }
        xml.push_str("</course-scribe-event>");
        let mut state = State::default();
        drive(xml.as_bytes(), &mut state).unwrap();
        assert_eq!(state.controls[0].gaps.len(), MAX_GAP_SCALES);
        let rules = state.gap_rules();
        assert_eq!(rules.gaps_at(&state.controls[0], 1000), &[(-11.25, 11.25)]);
        assert_eq!(rules.gaps_at(&state.controls[0], 100_001), &[(1.0, 2.0)]);
        assert_eq!(state.controls[0].gaps.len(), MAX_GAP_SCALES);
        let ev = state.finish().unwrap().0;
        assert_eq!(ev.courses.len(), 300);
        let with_old = ev
            .courses
            .iter()
            .filter(|c| c.stops[0].circle_gaps == [(-11.25, 11.25)])
            .count();
        assert_eq!(with_old, 300);
        // One scale more is refused.
        let over = xml.replace(
            "<location x=\"0\" y=\"0\"/>",
            "<location x=\"0\" y=\"0\"/><circle-gaps scale=\"99\">1:2</circle-gaps>",
        );
        assert!(matches!(
            read_ppen(over.as_bytes()),
            Err(CourseError::Limit(_))
        ));
    }

    #[test]
    fn item_scaling_picks_the_scaled_gaps() {
        // Relative to 1:15000, gaps written for 1:7500 before Purple Pen scaled them are copied over.
        let ev = event(
            "<course-appearance scale-sizes=\"RelativeTo15000\"/>",
            "><circle-gaps scale=\"7500\">10:20</circle-gaps>",
        );
        assert_eq!(ev.courses[0].stops[0].circle_gaps, vec![(10.0, 20.0)]);
        assert_eq!(ev.courses[1].stops[0].circle_gaps, vec![(10.0, 20.0)]);
        // Newer files say the gaps are already scaled: no 1:15000 entry, no gaps.
        let ev = event(
            "<course-appearance scale-sizes=\"RelativeTo15000\" scale-sizes-circle-gaps=\"true\"/>",
            "><circle-gaps scale=\"7500\">10:20</circle-gaps>",
        );
        assert!(ev.courses[0].stops[0].circle_gaps.is_empty());
        // Relative to the map: the map scale's entry.
        let ev = event(
            "<course-appearance scale-sizes=\"RelativeToMap\" scale-sizes-circle-gaps=\"true\"/>",
            "><circle-gaps scale=\"10000\">1:2</circle-gaps><circle-gaps scale=\"7500\">3:4</circle-gaps>",
        );
        assert_eq!(ev.courses[0].stops[0].circle_gaps, vec![(1.0, 2.0)]);
    }

    #[test]
    fn course_obj_ratio_follows_item_scaling() {
        // Map 1:10000; course A at 1:7500, course B without a print scale (Purple Pen's default 1:15000).
        let ratios = |appearance: &str| -> Vec<Option<f64>> {
            event(appearance, ">")
                .courses
                .iter()
                .map(|c| c.course_obj_ratio)
                .collect()
        };
        // No item scaling: the symbols keep their size on paper, so they take print over map scale in map mm.
        assert_eq!(ratios(""), [Some(0.75), Some(1.5)]);
        assert_eq!(
            ratios("<course-appearance scale-sizes=\"None\"/>"),
            [Some(0.75), Some(1.5)]
        );
        assert_eq!(
            ratios("<course-appearance scale-sizes=\"RelativeToMap\"/>"),
            [Some(1.0), Some(1.0)]
        );
        assert_eq!(
            ratios("<course-appearance scale-sizes=\"RelativeTo15000\"/>"),
            [Some(1.5), Some(1.5)]
        );
    }
}
