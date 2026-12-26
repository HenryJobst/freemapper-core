// SPDX-License-Identifier: AGPL-3.0-or-later

//! The patch of an existing `.ppen` ([`write_ppen_patch`]). The base file is read twice, by the reader (with
//! all its budgets) for the values Purple Pen and the reader see, and by the lossless parse (`base.rs`) for its
//! bytes. Event objects are matched to base objects; a matched object is merged field by field, an object
//! with no changed field keeps its original bytes, and everything the event does not mention is kept. Only
//! [`Deletions`] delete.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use quick_xml::Reader;
use quick_xml::events::Event;

use super::base::{Base, Object, Span, Store, base_text, parse_base};
use super::extras::{self as extras_out, Attrs};
use super::out::{Body, Child, Element, Style, escape_attr, escape_text, write_element};
use super::{
    AssignedIds, Entry, Frame, KeptObject, MAX_ID, Plan, PpenWriteError, SplitOut, Written,
    check_limits, check_variation_limits, circle_gaps_element, control_element,
    course_control_element, course_control_element_split, course_data, course_element,
    course_sequence, courses_element, directive_element, directive_symbols, exchange, leg_element,
    same_part, same_points, same_ranges, special_element, wants_map_issue,
};
use crate::CourseError;
use crate::extras::{ControlExtras, CustomSymbol, EventExtras, PpenExtras, StopExtras};
use crate::model::*;
use crate::ppen::{
    DEFAULT_PRINT_SCALE, GapRules, MAX_GAP_SCALES, PControl, PKind, State, gap_key, read_ppen_full,
    read_ppen_styled, scale, special_read,
};
use crate::variation::{SplitKind, VariationCourse};
use crate::xml::{drive, xml_err};

/// What a patch does beyond writing the event into the base file.
#[derive(Debug, Clone, Default)]
pub struct PatchOptions {
    /// Objects of the base file to delete.
    pub delete: Deletions,
    /// The event's ids are Purple Pen ids of this base file: the event was read from it, or from an earlier
    /// save of it, as with the file a course plan is linked to. Only then does the patch use them, to match a
    /// renamed course, a control with a new code or a special object that moved, and as the ids of new
    /// objects. With `false`, the default, every id of the event is ignored, so an event from another file
    /// cannot take over objects of this one through ids that happen to coincide.
    pub ids_from_base: bool,
}

/// Objects of the base file to delete, by Purple Pen id. A patch deletes nothing else: an object the event does
/// not mention is kept.
///
/// A deleted control takes its legs with it; the patch refuses to delete a control that a course of the
/// output still visits. A deleted course takes its course-controls with it and leaves the course lists of
/// the special objects; a special object left with no course is deleted too, as Purple Pen does
/// (`ChangeEvent.DeleteCourse`). Nothing the event holds can be deleted.
#[derive(Debug, Clone, Default)]
pub struct Deletions {
    pub controls: Vec<u32>,
    pub courses: Vec<u32>,
    pub specials: Vec<u32>,
}

/// Writes `event` into the `.ppen` file `base` and returns the patched file.
///
/// Event objects are matched to the objects of the base file, each base object at most once. Normal
/// controls match by code, courses by name, other controls by the code the reader gives them (`STA1`,
/// `FIN1` …) and then by kind and position, special objects by kind and points.
///
/// The event's ids count only with [`PatchOptions::ids_from_base`]. Then a normal control whose code is not in
/// the base file matches the normal control with its id (a code change), a course whose name is not there the
/// course with its id (a rename), another control a non-normal control with its id, and a special object the
/// one of the same kind with its id, each before the matches above. As a second guard, the ids are dropped
/// altogether if they contradict the base file: an event control or course whose code or name names a base
/// object with another id. That guard catches an event from another file only where a code or name
/// coincides, which is why the ids are off by default.
///
/// A matched object keeps the bytes of every field the event leaves as it is; changed fields are written
/// anew, and attributes and elements the writer does not know are carried. An object with no change keeps
/// its original bytes, so a patch with the event the reader read from `base` gives `base` back. The one
/// exception is a course `<options>` without `description-kind` (as the 0.4.0 writer wrote it), which Purple
/// Pen refuses: it gets `description-kind="symbols"`. New objects
/// get the event's id if it is free, else the largest id plus one, and go after the last object of their
/// kind in the base file's style. The `<event>` element is never changed.
pub fn write_ppen_patch(
    base: &[u8],
    event: &RawEvent,
    options: &PatchOptions,
) -> Result<Written, PpenWriteError> {
    write_ppen_patch_styled(base, event, &SpecialStyles::default(), options)
}

/// Writes `event` into `base` like [`write_ppen_patch`], with the look of its texts and lines from `styles`
/// (keyed by the index in `event.specials`). A part of the look the object has no entry for is left as the
/// file has it; a new object gets Purple Pen's default.
pub fn write_ppen_patch_styled(
    base: &[u8],
    event: &RawEvent,
    styles: &SpecialStyles,
    options: &PatchOptions,
) -> Result<Written, PpenWriteError> {
    write_ppen_patch_full(base, event, styles, &PpenExtras::default(), options)
}

/// Writes `event` into `base` like [`write_ppen_patch_styled`], with what the model leaves out from `extras`
/// (core ADR 0060). The `<event>` element is no longer left as it is: every setting of [`EventExtras`] that is
/// `Some` is written, the others stay as the file has them, and attributes and elements the writer does not
/// know are carried. A symbol text is replaced only when it differs from the file's, matched by its symbol.
/// An entry of `extras.controls` or `extras.stops` is the whole truth for its object, and an object without an
/// entry keeps what the file has. Settings of `extras.event.appearance.scale_sizes` that differ from the
/// file's key the circle gaps of the event's courses anew; a patch that would leave the gaps of a course the
/// event does not mention at the old key is refused, since Purple Pen would no longer find them. With empty
/// extras the result is that of `write_ppen_patch_styled`, byte for byte.
pub fn write_ppen_patch_full(
    base: &[u8],
    event: &RawEvent,
    styles: &SpecialStyles,
    extras: &PpenExtras,
    options: &PatchOptions,
) -> Result<Written, PpenWriteError> {
    write_ppen_patch_variations(base, event, &[], styles, extras, options)
}

/// Writes `event` and its variation courses into `base` like [`write_ppen_patch_full`]. A variation course
/// (a course with forks and loops, see [`crate::variation`]) is matched to the course of the base file with
/// its name, or, with [`PatchOptions::ids_from_base`], its id, and its course-control graph is rewritten from
/// the given [`VariationCourse`]:
///
/// - A course-control whose `Node::cc` is one of the base course's keeps its id and, field by field, its
///   bytes: the element is rewritten only where control, map exchange, flip, points, `next`, number
///   location or the fork or loop it belongs to changed. Any other node gets a new id after the largest
///   course-control id of the base file. A course-control of the base course that no node names is deleted.
///   With the graph the reader read, the file comes back byte for byte.
/// - The course data, the legs the course runs and the circle gaps of its stops are merged as for a plain
///   course, and the rules for legs and circle gaps that other courses of the file share apply.
/// - A variation course that no base course matches is added as a new course. A base variation course that
///   no variation course names stays as it is, and so do the base courses that an event course does not
///   name. A name that matches a plain course of the base file, or that an event course carries too, is
///   refused.
/// - The position of the course among the others follows its [`VariationCourse::index`] as for a new file;
///   a matched course keeps its `order` while the sequence stays the base's.
///
/// The ids of the variation courses come back in [`AssignedIds::variation_courses`]. An event course that
/// matches a variation course of the base file is still refused: pass the course as a variation course.
pub fn write_ppen_patch_variations(
    base: &[u8],
    event: &RawEvent,
    variations: &[VariationCourse],
    styles: &SpecialStyles,
    extras: &PpenExtras,
    options: &PatchOptions,
) -> Result<Written, PpenWriteError> {
    let text = base_text(base)?;
    let parsed = parse_base(text)?;
    // The extras of the file are read only when there is something to compare them with, so that a patch
    // without extras reads exactly what it always did.
    let (reader, reader_styles, base_extras) = if extras.is_empty() {
        let (r, s) = read_ppen_styled(base)?;
        (r, s, PpenExtras::default())
    } else {
        read_ppen_full(base)?
    };
    let mut st = State::default();
    drive(base, &mut st)?;
    check_limits(event)?;
    check_variation_limits(event, variations)?;
    extras_out::check_extras(extras, event)?;
    let view = View::new(text, &parsed, &st, &reader, &reader_styles)?;
    Patch::new(
        event,
        variations,
        styles,
        extras,
        &base_extras,
        &view,
        options,
    )?
    .write()
}

fn mismatch() -> PpenWriteError {
    CourseError::Xml("the base file reads differently in the reader and in the patch".into()).into()
}

/// The base file as the reader and the lossless parse see it, indexed for the patch.
struct View<'a> {
    text: &'a str,
    base: &'a Base<'a>,
    st: &'a State,
    reader: &'a RawEvent,
    reader_styles: &'a SpecialStyles,
    rules: GapRules,
    standard: String,
    /// Indices into `base.objects`, parallel to `st.controls`, `st.courses` and `st.specials`.
    control_objs: Vec<usize>,
    course_objs: Vec<usize>,
    special_objs: Vec<usize>,
    cc_objs: HashMap<i64, usize>,
    /// Per leg object: its pair of control ids.
    leg_pairs: Vec<(usize, (i64, i64))>,
    /// The first leg object of each pair, the one Purple Pen and the reader use.
    leg_objs: HashMap<(i64, i64), usize>,
    control_by_id: HashMap<i64, usize>,
    course_by_id: HashMap<i64, usize>,
    special_by_id: HashMap<i64, usize>,
    /// Per base course: its course-control ids in chain order, `None` for a variation course.
    chains: Vec<Option<Vec<i64>>>,
    /// Per base special: the index of the reader's special, if the reader reads it.
    read_specials: Vec<Option<usize>>,
}

fn int_attr(o: &Object<'_>, name: &str) -> Option<i64> {
    o.attrs
        .iter()
        .find(|(k, _)| *k == name)
        .and_then(|(_, v)| v.trim().parse().ok())
}

impl<'a> View<'a> {
    fn new(
        text: &'a str,
        base: &'a Base<'a>,
        st: &'a State,
        reader: &'a RawEvent,
        reader_styles: &'a SpecialStyles,
    ) -> Result<View<'a>, PpenWriteError> {
        let mut v = View {
            reader_styles,
            text,
            base,
            st,
            reader,
            rules: st.gap_rules(),
            standard: st.standard.clone().unwrap_or_else(|| "2004".into()),
            control_objs: Vec::new(),
            course_objs: Vec::new(),
            special_objs: Vec::new(),
            cc_objs: HashMap::new(),
            leg_pairs: Vec::new(),
            leg_objs: HashMap::new(),
            control_by_id: HashMap::new(),
            course_by_id: HashMap::new(),
            special_by_id: HashMap::new(),
            chains: Vec::with_capacity(st.courses.len()),
            read_specials: Vec::with_capacity(st.specials.len()),
        };
        for (i, o) in base.objects.iter().enumerate() {
            match o.kind {
                Store::Control => {
                    v.control_by_id.insert(o.id, v.control_objs.len());
                    v.control_objs.push(i);
                }
                Store::Course => {
                    v.course_by_id.insert(o.id, v.course_objs.len());
                    v.course_objs.push(i);
                }
                Store::Special => {
                    v.special_by_id.insert(o.id, v.special_objs.len());
                    v.special_objs.push(i);
                }
                Store::CourseControl => {
                    v.cc_objs.insert(o.id, i);
                }
                Store::Leg => {
                    let pair = int_attr(o, "start-control").zip(int_attr(o, "end-control"));
                    let pair = pair.ok_or_else(mismatch)?;
                    v.leg_pairs.push((i, pair));
                    v.leg_objs.entry(pair).or_insert(i);
                }
            }
        }
        if v.control_objs.len() != st.controls.len()
            || reader.controls.len() != st.controls.len()
            || v.course_objs.len() != st.courses.len()
            || v.special_objs.len() != st.specials.len()
        {
            return Err(mismatch());
        }
        for pc in &st.courses {
            let mut chain = Vec::new();
            let mut seen = HashSet::new();
            let mut next = pc.first;
            let mut variation = false;
            while let Some(id) = next {
                let Some(cc) = st.ccs.get(&id).filter(|_| seen.insert(id)) else {
                    break;
                };
                if cc.split.is_some() {
                    variation = true;
                    break;
                }
                chain.push(id);
                next = cc.next;
            }
            v.chains.push((!variation).then_some(chain));
        }
        let mut next = 0;
        for ps in &st.specials {
            let read = special_read(&ps.kind, ps.locations.len());
            v.read_specials.push(read.then(|| {
                next += 1;
                next - 1
            }));
        }
        if next != reader.specials.len() {
            return Err(mismatch());
        }
        Ok(v)
    }

    fn object(&self, i: usize) -> &'a Object<'a> {
        &self.base.objects[i]
    }

    /// The course-control ids of base course `bi`: the first one, then what its `next` links, groups and
    /// joins lead to, each once.
    fn graph_ccs(&self, bi: usize) -> Vec<i64> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut todo: Vec<i64> = self.st.courses[bi].first.into_iter().collect();
        while let Some(id) = todo.pop() {
            let Some(cc) = self.st.ccs.get(&id) else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            out.push(id);
            if let Some(s) = &cc.split {
                todo.extend(s.members.iter().rev());
                todo.extend(s.end);
            }
            todo.extend(cc.next);
        }
        out
    }

    fn course_label(&self, bi: usize) -> &str {
        &self.st.courses[bi].name
    }
}

/// The event control `ec` is a map issue point in the file: a start (as the reader reads one) matched to one.
fn is_map_issue(ec: &Control<RawPoint>, pc: &PControl) -> bool {
    ec.kind == ControlKind::Start && pc.kind == PKind::MapIssue
}

/// The column C symbol of a description.
fn symbol_of(d: &Option<Description>) -> Option<&str> {
    d.as_ref().and_then(|d| d.columns[0].as_deref())
}

/// The symbol a finish, crossing point or map issue point of the base file keeps: its own, when the event
/// control matched to it has the same kind and gives no symbol.
fn kept_symbol<'v>(
    ec: &Control<RawPoint>,
    pc: &PControl,
    rc: &'v Control<RawPoint>,
) -> Option<&'v str> {
    let same = match ec.kind {
        ControlKind::Finish => pc.kind == PKind::Finish,
        ControlKind::CrossingPoint => pc.kind == PKind::CrossingPoint,
        ControlKind::Start => pc.kind == PKind::MapIssue,
        _ => false,
    };
    if !same || symbol_of(&ec.description).is_some() {
        return None;
    }
    symbol_of(&rc.description)
}

/// A kind of control as one number, a map issue point counting as a start (as the reader reads it).
fn kind_code(k: ControlKind) -> u8 {
    match k {
        ControlKind::Control => 0,
        ControlKind::Start => 1,
        ControlKind::Finish => 2,
        ControlKind::CrossingPoint => 3,
        ControlKind::MapExchange => 4,
        ControlKind::EndOfMarkedRoute => 5,
    }
}

fn pkind_code(k: PKind) -> u8 {
    match k {
        PKind::Normal => 0,
        PKind::Start | PKind::MapIssue => 1,
        PKind::Finish => 2,
        PKind::CrossingPoint => 3,
        PKind::MapExchange => 4,
    }
}

/// The bits of `v` as an `f32`, `-0` as `0`: a hash key for numbers compared as Purple Pen stores them.
fn bits(v: f64) -> u32 {
    let f = v as f32;
    if f == 0.0 { 0 } else { f.to_bits() }
}

fn f32o(v: Option<f64>) -> Option<u32> {
    v.map(bits)
}

/// What a special object looks like, without id and courses: kind, points, and text and size of a text.
type Geometry = (&'static str, Vec<(u32, u32)>, Option<(String, u32)>);

fn geometry(s: &Special<RawPoint>) -> Geometry {
    let pts = |p: &[RawPoint]| -> Vec<(u32, u32)> {
        p.iter().map(|p| (bits(p.x_mm), bits(p.y_mm))).collect()
    };
    let rings =
        |r: &[Vec<RawPoint>]| -> Vec<(u32, u32)> { r.iter().flat_map(|r| pts(r)).collect() };
    match s {
        Special::FirstAid { pt, .. } => ("first-aid", pts(std::slice::from_ref(pt)), None),
        Special::Water { pt, .. } => ("water", pts(std::slice::from_ref(pt)), None),
        Special::ForbiddenRoute { path, .. } => ("forbidden-route", pts(path), None),
        Special::Boundary { path, .. } => ("boundary", pts(path), None),
        Special::Line { path, .. } => ("line", pts(path), None),
        Special::MarkedRoute { path, .. } => ("marked-route", pts(path), None),
        Special::OutOfBounds { rings: r, .. } => ("out-of-bounds", rings(r), None),
        Special::Dangerous { rings: r, .. } => ("dangerous-area", rings(r), None),
        Special::WhiteOut { rings: r, .. } => ("white-out", rings(r), None),
        Special::RegistrationMark { pt, .. } => {
            ("registration-mark", pts(std::slice::from_ref(pt)), None)
        }
        Special::OptionalCrossing { pt, .. } => (
            "optional-crossing-point",
            pts(std::slice::from_ref(pt)),
            None,
        ),
        Special::TemporaryConstruction { rings: r, .. } => {
            ("temporary-construction", rings(r), None)
        }
        Special::Image { from, to, .. } => ("image", pts(&[*from, *to]), None),
        Special::Descriptions { from, to, .. } => ("descriptions", pts(&[*from, *to]), None),
        Special::Rectangle { from, to, .. } => ("rectangle", pts(&[*from, *to]), None),
        Special::Ellipse { from, to, .. } => ("ellipse", pts(&[*from, *to]), None),
        Special::Text {
            pt, text, size_mm, ..
        } => (
            "text",
            pts(std::slice::from_ref(pt)),
            Some((text.clone(), bits(*size_mm))),
        ),
    }
}

/// The parts of a special object beyond kind and points, each as a key and a canonical text that compares as
/// Purple Pen stores it (`f32`). An optional part the object leaves out is not listed: the patch then keeps
/// what the file has.
fn parts(
    s: &Special<RawPoint>,
    styles: &SpecialStyles,
    index: usize,
) -> Vec<(&'static str, String)> {
    fn colour(c: &SpecialColor) -> String {
        match c {
            SpecialColor::Black => "black".into(),
            SpecialColor::Purple => "purple".into(),
            SpecialColor::LowerPurple => "lower-purple".into(),
            SpecialColor::Cmyk { c, m, y, k } => {
                format!("{},{},{},{}", bits(*c), bits(*m), bits(*y), bits(*k))
            }
        }
    }
    let mut out = Vec::new();
    match s {
        Special::Text { text, size_mm, .. } => {
            out.push(("text", text.clone()));
            out.push(("size", bits(*size_mm).to_string()));
            if let Some(style) = styles.texts.get(&index) {
                out.push((
                    "font",
                    format!(
                        "{}|{}|{}|{}",
                        style.font, style.bold, style.italic, style.auto_size
                    ),
                ));
                if let Some((w, h)) = style.box_mm {
                    out.push(("box", format!("{},{}", bits(w), bits(h))));
                }
                if let Some(c) = &style.color {
                    out.push(("color", colour(c)));
                }
            }
        }
        Special::Line { .. } | Special::Rectangle { .. } | Special::Ellipse { .. } => {
            if let Special::Rectangle {
                corner_radius_mm, ..
            } = s
            {
                out.push(("radius", bits(*corner_radius_mm).to_string()));
            }
            if let Some(a) = styles.lines.get(&index) {
                out.push((
                    "appearance",
                    format!(
                        "{:?}|{}|{}|{:?}|{:?}",
                        a.kind,
                        colour(&a.color),
                        bits(a.width_mm),
                        f32o(a.gap_mm),
                        f32o(a.dash_mm)
                    ),
                ));
            }
        }
        Special::OptionalCrossing {
            orientation_deg,
            stretch,
            ..
        } => {
            out.push(("orientation", bits(*orientation_deg).to_string()));
            if let Some(v) = stretch {
                out.push(("stretch", bits(*v).to_string()));
            }
        }
        Special::Image {
            format,
            data_base64,
            ..
        } => {
            out.push(("format", format.clone()));
            out.push(("data", data_base64.clone()));
        }
        Special::Descriptions {
            columns: Some(n), ..
        } => out.push(("columns", n.to_string())),
        _ => {}
    }
    out
}

/// For each event object, the index of its base object (into `st.controls`, `st.courses`, `st.specials`).
struct Matches {
    controls: Vec<Option<usize>>,
    courses: Vec<Option<usize>>,
    /// The base course of each variation course.
    variations: Vec<Option<usize>>,
    specials: Vec<Option<usize>>,
    /// The event's ids are used: the caller says they come from the base file, and they agree with it
    /// wherever a code or name also matches.
    trusted: bool,
}

/// Gives event object `ei` the base object `bi`, which no other object gets.
fn take(ei: usize, bi: usize, taken: &mut [bool], matched: &mut [Option<usize>]) {
    taken[bi] = true;
    matched[ei] = Some(bi);
}

/// The base control of each event control: by code, then by trusted id, then a derived point by
/// its code or its place.
fn match_controls(
    ev: &RawEvent,
    v: &View<'_>,
    by_code: &HashMap<&str, usize>,
    by_derived: &HashMap<&str, usize>,
    trusted: bool,
) -> Vec<Option<usize>> {
    let st = v.st;
    let given = |id: Option<u32>| id.filter(|_| trusted).map(i64::from);
    let mut taken = vec![false; st.controls.len()];
    let mut controls = vec![None; ev.controls.len()];
    for (ei, c) in ev.controls.iter().enumerate() {
        if c.kind == ControlKind::Control
            && let Some(&bi) = by_code.get(c.code.as_str())
            && !taken[bi]
        {
            take(ei, bi, &mut taken, &mut controls);
        }
    }
    for (ei, c) in ev.controls.iter().enumerate() {
        if controls[ei].is_some() {
            continue;
        }
        if let Some(&bi) = given(c.id).and_then(|id| v.control_by_id.get(&id))
            && !taken[bi]
        {
            let fits = if c.kind == ControlKind::Control {
                !by_code.contains_key(c.code.as_str()) && st.controls[bi].kind == PKind::Normal
            } else {
                st.controls[bi].kind != PKind::Normal
            };
            if fits {
                take(ei, bi, &mut taken, &mut controls);
            }
        }
    }
    for (ei, c) in ev.controls.iter().enumerate() {
        if controls[ei].is_none()
            && c.kind != ControlKind::Control
            && let Some(&bi) = by_derived.get(c.code.as_str())
            && !taken[bi]
        {
            take(ei, bi, &mut taken, &mut controls);
        }
    }
    let mut by_place: HashMap<(u8, u32, u32), Vec<usize>> = HashMap::new();
    for (bi, pc) in st.controls.iter().enumerate() {
        if pc.kind != PKind::Normal
            && !taken[bi]
            && let Some(p) = pc.position
        {
            by_place
                .entry((pkind_code(pc.kind), bits(p.x_mm), bits(p.y_mm)))
                .or_default()
                .push(bi);
        }
    }
    for (ei, c) in ev.controls.iter().enumerate() {
        if controls[ei].is_none()
            && c.kind != ControlKind::Control
            && let Some(p) = c.position
            && let Some(list) = by_place.get(&(kind_code(c.kind), bits(p.x_mm), bits(p.y_mm)))
            && let Some(&bi) = list.iter().find(|&&bi| !taken[bi])
        {
            take(ei, bi, &mut taken, &mut controls);
        }
    }
    controls
}

fn match_objects(
    ev: &RawEvent,
    variations: &[VariationCourse],
    v: &View<'_>,
    ids_from_base: bool,
) -> Result<Matches, PpenWriteError> {
    let st = v.st;
    let mut by_code: HashMap<&str, usize> = HashMap::new();
    let mut by_derived: HashMap<&str, usize> = HashMap::new();
    for (i, rc) in v.reader.controls.iter().enumerate() {
        let map = if st.controls[i].kind == PKind::Normal {
            &mut by_code
        } else {
            &mut by_derived
        };
        map.insert(rc.code.as_str(), i);
    }
    let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, pc) in st.courses.iter().enumerate() {
        by_name.entry(pc.name.as_str()).or_default().push(i);
    }

    // Ids from another file: an id that disagrees with the base object the code or name names.
    let mut trusted = ids_from_base;
    for c in &ev.controls {
        let map = if c.kind == ControlKind::Control {
            &by_code
        } else {
            &by_derived
        };
        if let (Some(id), Some(&bi)) = (c.id, map.get(c.code.as_str()))
            && st.controls[bi].id != i64::from(id)
        {
            trusted = false;
        }
    }
    for c in &ev.courses {
        if let (Some(id), Some(list)) = (c.id, by_name.get(c.name.as_str()))
            && !list.iter().any(|&bi| st.courses[bi].id == i64::from(id))
        {
            trusted = false;
        }
    }
    for c in variations {
        if let (Some(id), Some(list)) = (c.id, by_name.get(c.name.as_str()))
            && !list.iter().any(|&bi| st.courses[bi].id == i64::from(id))
        {
            trusted = false;
        }
    }
    let given = |id: Option<u32>| id.filter(|_| trusted).map(i64::from);

    let controls = match_controls(ev, v, &by_code, &by_derived, trusted);

    // Courses.
    let mut taken = vec![false; st.courses.len()];
    let mut courses = vec![None; ev.courses.len()];
    for (ei, c) in ev.courses.iter().enumerate() {
        if let Some(list) = by_name.get(c.name.as_str())
            && let Some(&bi) = list.iter().find(|&&bi| !taken[bi])
        {
            take(ei, bi, &mut taken, &mut courses);
        }
    }
    for (ei, c) in ev.courses.iter().enumerate() {
        if courses[ei].is_none()
            && !by_name.contains_key(c.name.as_str())
            && let Some(&bi) = given(c.id).and_then(|id| v.course_by_id.get(&id))
            && !taken[bi]
        {
            take(ei, bi, &mut taken, &mut courses);
        }
    }
    for (ei, c) in ev.courses.iter().enumerate() {
        if let Some(bi) = courses[ei]
            && v.chains[bi].is_none()
        {
            return Err(PpenWriteError::Unsupported(format!(
                "course {} matches course {} of the base file, which has forks or loops (Purple Pen \
                 variations); hand it to the patch as a variation course",
                c.name,
                v.course_label(bi)
            )));
        }
    }

    // Variation courses: by name, then by id.
    let mut names: HashSet<&str> = ev.courses.iter().map(|c| c.name.as_str()).collect();
    let mut matched = vec![None; variations.len()];
    for c in variations {
        if !names.insert(c.name.as_str()) {
            return Err(PpenWriteError::Invalid(format!(
                "two courses of the event are named {}",
                c.name
            )));
        }
    }
    for (vi, c) in variations.iter().enumerate() {
        if let Some(list) = by_name.get(c.name.as_str())
            && let Some(&bi) = list.iter().find(|&&bi| !taken[bi])
        {
            take(vi, bi, &mut taken, &mut matched);
        }
    }
    for (vi, c) in variations.iter().enumerate() {
        if matched[vi].is_none()
            && !by_name.contains_key(c.name.as_str())
            && let Some(&bi) = given(c.id).and_then(|id| v.course_by_id.get(&id))
            && !taken[bi]
        {
            take(vi, bi, &mut taken, &mut matched);
        }
    }
    for (vi, c) in variations.iter().enumerate() {
        if let Some(bi) = matched[vi]
            && v.chains[bi].is_some()
        {
            return Err(PpenWriteError::Unsupported(format!(
                "variation course {} matches course {} of the base file, which has no forks or loops; \
                 the patch does not turn a plain course into a variation course",
                c.name,
                v.course_label(bi)
            )));
        }
    }

    // Special objects, only those the reader reads.
    let mut taken = vec![false; st.specials.len()];
    let mut specials = vec![None; ev.specials.len()];
    for (ei, s) in ev.specials.iter().enumerate() {
        if let Some(&bi) = given(s.id()).and_then(|id| v.special_by_id.get(&id))
            && v.read_specials[bi].is_some()
            && st.specials[bi].kind == geometry(s).0
            && !taken[bi]
        {
            take(ei, bi, &mut taken, &mut specials);
        }
    }
    let mut by_shape: HashMap<Geometry, Vec<usize>> = HashMap::new();
    for (bi, ri) in v.read_specials.iter().enumerate() {
        if let Some(ri) = ri
            && !taken[bi]
        {
            by_shape
                .entry(geometry(&v.reader.specials[*ri]))
                .or_default()
                .push(bi);
        }
    }
    for (ei, s) in ev.specials.iter().enumerate() {
        if specials[ei].is_none()
            && let Some(list) = by_shape.get(&geometry(s))
            && let Some(&bi) = list.iter().find(|&&bi| !taken[bi])
        {
            take(ei, bi, &mut taken, &mut specials);
        }
    }
    Ok(Matches {
        controls,
        courses,
        variations: matched,
        specials,
        trusted,
    })
}

/// The largest id among `ids` that Purple Pen can hold, 0 if none.
fn max_id(ids: impl Iterator<Item = i64>) -> u32 {
    ids.filter(|i| *i > 0)
        .map(|i| u32::try_from(i.min(i64::from(MAX_ID))).unwrap_or(MAX_ID))
        .max()
        .unwrap_or(0)
}

/// Counts up from the largest id of a store.
struct NextId {
    last: u32,
    what: &'static str,
}

impl NextId {
    fn take(&mut self) -> Result<u32, PpenWriteError> {
        if self.last >= MAX_ID {
            return Err(PpenWriteError::Limit(format!(
                "no {} id left below {MAX_ID}",
                self.what
            )));
        }
        self.last += 1;
        Ok(self.last)
    }
}

/// Ids of one store: a matched object keeps its base id; another takes its given id if that is free in the
/// store, else the largest id of base and event plus one.
fn patch_ids(
    given: &[Option<u32>],
    matched: &[Option<i64>],
    base_ids: &[i64],
    what: &'static str,
) -> Result<Vec<u32>, PpenWriteError> {
    let valid = |id: &Option<u32>| id.filter(|i| (1..=MAX_ID).contains(i));
    let mut next = NextId {
        last: max_id(base_ids.iter().copied())
            .max(given.iter().filter_map(valid).max().unwrap_or(0)),
        what,
    };
    let mut used: HashSet<i64> = base_ids.iter().copied().collect();
    let mut out = Vec::with_capacity(given.len());
    for (g, m) in given.iter().zip(matched) {
        out.push(match (m, valid(g)) {
            (Some(b), _) => u32::try_from(*b).unwrap_or(0),
            (None, Some(g)) if used.insert(i64::from(g)) => g,
            _ => {
                let id = next.take()?;
                used.insert(i64::from(id));
                id
            }
        });
    }
    Ok(out)
}

/// One attribute of a written element: carried from the base text, or new (escaped when written).
enum AttrOut<'t> {
    Base(&'t str, &'t str),
    New(String, String),
}

enum KidOut<'t> {
    /// A child element of the base file, as it is.
    Base(&'t str),
    /// A child element of the base file, merged; without indent and line end.
    Text(String),
    New(Element),
}

/// The position of a child in Purple Pen's write order (`WriteAttributesAndContent`), then the scale of
/// circle gaps (`gaps` before `circle-gaps`). Unknown children go last.
type Rank = (u8, i64, u8);

fn rank(store: Option<Store>, name: &str, scale: i64) -> Rank {
    let r = match store {
        None => 0,
        Some(Store::Control) => match name {
            "code" => 0,
            "location" => 1,
            "description" => 2,
            "punch-pattern" => 3,
            "gaps" => return (4, scale, 0),
            "circle-gaps" => return (4, scale, 1),
            "description-text" => 5,
            "description-text-line" => 6,
            _ => u8::MAX,
        },
        Some(Store::Course) => match name {
            "name" => 0,
            "secondary-title" => 1,
            "labels" => 2,
            "first" => 3,
            "print-area" => 4,
            "options" => 5,
            "relay" => 6,
            "relay-branch" => 7,
            "part-options" => 8,
            _ => u8::MAX,
        },
        Some(Store::CourseControl) => match name {
            "next" => 0,
            "variation" => 1,
            "number-location" => 2,
            "description-text-line" => 3,
            _ => u8::MAX,
        },
        Some(Store::Leg) => match name {
            "flagging" => 0,
            "bends" => 1,
            "gaps" => 2,
            _ => u8::MAX,
        },
        Some(Store::Special) => match name {
            "text" => 0,
            "image-data" => 1,
            "appearance" | "font" => 2,
            "location" => 3,
            "courses" => 4,
            _ => u8::MAX,
        },
    };
    (r, 0, 0)
}

/// The position of a child of `<event>` in Purple Pen's write order; unknown children go last.
fn event_rank(name: &str) -> u8 {
    [
        "title",
        "notes",
        "map",
        "standards",
        "all-controls",
        "print-area",
        "numbering",
        "punch-card",
        "course-appearance",
        "descriptions",
        "ocad",
        "custom-symbol-text",
        "livelox",
    ]
    .iter()
    .position(|n| *n == name)
    .map_or(u8::MAX, |i| i as u8)
}

/// The child `name` of `m` with the attributes `attrs`: the child of the file with those attributes set (and
/// `drops` taken out), or a new child. Attributes of the file the extras do not name keep their place.
fn merge_element(
    m: &mut Merge<'_>,
    name: &'static str,
    mut attrs: Attrs,
    drops: &[&str],
    style: &Style,
) -> Result<(), PpenWriteError> {
    if attrs.is_empty() && drops.is_empty() {
        return Ok(());
    }
    let Some(i) = m.find_kid(name) else {
        // Purple Pen refuses `descriptions` without a language.
        if name == "descriptions" && !attrs.iter().any(|(k, _)| *k == "lang") {
            attrs.insert(0, ("lang", "en".into()));
        }
        m.push(Element {
            name,
            attrs: attrs.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            body: Body::Empty,
        });
        return Ok(());
    };
    let mut s = Merge::sub(m.text, &m.base_kids[i].0)?;
    for (k, base) in s.base_attrs.clone() {
        if drops.contains(&k) {
            s.drop_attr(k);
            continue;
        }
        match attrs.iter().find(|(n, _)| *n == k) {
            Some((_, new)) => s.attr(k, same_attr(k, base, new), Some(new.clone())),
            None => s.attr(k, true, None),
        }
    }
    for (n, new) in &attrs {
        if !s.base_attrs.iter().any(|(k, _)| k == n) {
            s.attr(n, false, Some(new.clone()));
        }
    }
    if let Some(t) = s.finish(name, 2, style) {
        m.replace_kid(i, t);
    }
    Ok(())
}

/// The value of attribute `name` in the file is the one the writer would write: as numbers as Purple Pen
/// stores them (`f32`), as truth values (`1` is `true`), else as text (the colour of the descriptions without
/// regard to case).
fn same_attr(name: &str, base: &str, new: &str) -> bool {
    let (b, n) = (base.trim(), new.trim());
    let truth = |t: &str| match t {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    };
    if matches!(n, "true" | "false") {
        return truth(b) == truth(n);
    }
    if let (Ok(x), Ok(y)) = (b.parse::<f32>(), n.parse::<f32>()) {
        return x == y;
    }
    if name == "color" {
        return b.eq_ignore_ascii_case(n);
    }
    b == n
}

/// The custom symbol text of `m` at child `i`, which the file reads as `base`, changed to `new`: its
/// `show-key` and the texts that differ, the others kept as they are. `None` when the element cannot be
/// merged text by text (an older file with the text right inside it): the caller writes a new element.
fn merge_symbol(
    m: &Merge<'_>,
    i: usize,
    base: &CustomSymbol,
    new: &CustomSymbol,
    style: &Style,
) -> Result<Option<String>, PpenWriteError> {
    let mut s = Merge::sub(m.text, &m.base_kids[i].0)?;
    let at: Vec<usize> = (0..s.base_kids.len())
        .filter(|&k| s.base_kids[k].1 == "text")
        .collect();
    if at.len() != base.texts.len() {
        return Ok(None);
    }
    s.attr("iof-2004-ref", true, None);
    s.attr(
        "show-key",
        base.show_key == new.show_key,
        Some(new.show_key.to_string()),
    );
    for (k, t) in new.texts.iter().enumerate() {
        match (at.get(k), base.texts.get(k)) {
            (Some(&b), Some(old)) if old == t => s.keep_kid(b),
            (Some(&b), _) => {
                s.drop_kid(b);
                s.push(extras_out::symbol_text_element(&new.iof_ref, t)?);
            }
            (None, _) => s.push(extras_out::symbol_text_element(&new.iof_ref, t)?),
        }
    }
    for &b in at.iter().skip(new.texts.len()) {
        s.drop_kid(b);
    }
    Ok(Some(
        s.finish("custom-symbol-text", 2, style)
            .unwrap_or_else(|| m.text[m.base_kids[i].0.clone()].to_string()),
    ))
}

/// The name of the element that starts at the beginning of `t`.
fn name_at(t: &str) -> &str {
    let t = t.get(1..).unwrap_or("");
    let end = t
        .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
        .unwrap_or(t.len());
    &t[..end]
}

/// One element of the base text below the top level: its start tag, attributes and child elements.
struct Sub<'t> {
    head: Span,
    attrs: Vec<(&'t str, &'t str)>,
    children: Vec<Span>,
}

/// `part`, borrowed from `text` by quick-xml, as a slice of `text`.
fn slice_in<'t>(text: &'t str, part: &str) -> Result<&'t str, PpenWriteError> {
    let start = (part.as_ptr() as usize).wrapping_sub(text.as_ptr() as usize);
    start
        .checked_add(part.len())
        .and_then(|end| text.get(start..end))
        .ok_or_else(mismatch)
}

/// Parses the element at `span` of `text` (already checked by the base parse).
fn sub(text: &str, span: Span) -> Result<Sub<'_>, PpenWriteError> {
    let part = &text[span.clone()];
    let mut reader = Reader::from_str(part);
    let at = |p: u64| span.start + usize::try_from(p).unwrap_or(usize::MAX - span.start);
    let mut depth = 0usize;
    let mut out = Sub {
        head: span.start..span.start,
        attrs: Vec::new(),
        children: Vec::new(),
    };
    let mut child_start = 0;
    loop {
        let before = at(reader.buffer_position());
        let event = reader.read_event().map_err(xml_err)?;
        let after = at(reader.buffer_position());
        match &event {
            Event::Start(e) | Event::Empty(e) => {
                let empty = matches!(event, Event::Empty(_));
                match depth {
                    0 => {
                        out.head = before..after;
                        for a in e.attributes() {
                            let a = a.map_err(xml_err)?;
                            out.attrs.push((
                                slice_in(text, a.key.as_ref())?,
                                slice_in(text, a.value.as_ref())?,
                            ));
                        }
                        if empty {
                            break;
                        }
                    }
                    1 if empty => out.children.push(before..after),
                    1 => child_start = before,
                    _ => {}
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                match depth {
                    0 => break,
                    1 => out.children.push(child_start..after),
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

/// The integer attribute `name` of the element at `span`, if it has one.
fn sub_int(text: &str, span: &Span, name: &str) -> Option<i64> {
    sub(text, span.clone())
        .ok()?
        .attrs
        .iter()
        .find(|(k, _)| *k == name)
        .and_then(|(_, v)| v.trim().parse().ok())
}

/// An element of the base text rebuilt field by field: attributes and children the caller decides on, and
/// everything else carried as it is.
struct Merge<'t> {
    text: &'t str,
    store: Option<Store>,
    head: &'t str,
    base_attrs: Vec<(&'t str, &'t str)>,
    base_kids: Vec<(Span, &'t str)>,
    attr_used: Vec<bool>,
    kid_used: Vec<bool>,
    attrs: Vec<AttrOut<'t>>,
    kids: Vec<(Rank, KidOut<'t>)>,
    changed: bool,
    head_changed: bool,
    /// The children are those of `<event>`, in the order of its own write.
    event: bool,
}

impl<'t> Merge<'t> {
    fn new(
        text: &'t str,
        store: Option<Store>,
        head: Span,
        attrs: Vec<(&'t str, &'t str)>,
        children: &[Span],
    ) -> Merge<'t> {
        let base_kids: Vec<(Span, &'t str)> = children
            .iter()
            .map(|s| (s.clone(), name_at(&text[s.clone()])))
            .collect();
        Merge {
            text,
            store,
            head: &text[head],
            attr_used: vec![false; attrs.len()],
            kid_used: vec![false; base_kids.len()],
            base_attrs: attrs,
            base_kids,
            attrs: Vec::new(),
            kids: Vec::new(),
            changed: false,
            head_changed: false,
            event: false,
        }
    }

    /// The `<event>` element at `span`.
    fn event(text: &'t str, span: &Span) -> Result<Merge<'t>, PpenWriteError> {
        let mut m = Merge::sub(text, span)?;
        m.event = true;
        Ok(m)
    }

    fn rank_of(&self, name: &str, scale: i64) -> Rank {
        if self.event {
            (event_rank(name), 0, 0)
        } else {
            rank(self.store, name, scale)
        }
    }

    fn object(text: &'t str, o: &Object<'t>) -> Merge<'t> {
        Merge::new(
            text,
            Some(o.kind),
            o.head.clone(),
            o.attrs.clone(),
            &o.children,
        )
    }

    fn sub(text: &'t str, span: &Span) -> Result<Merge<'t>, PpenWriteError> {
        let s = sub(text, span.clone())?;
        Ok(Merge::new(text, None, s.head, s.attrs, &s.children))
    }

    /// An attribute the writer owns: the base text if the value is the same, else `new` (none drops it).
    fn attr(&mut self, name: &str, same: bool, new: Option<String>) {
        let found = self.base_attrs.iter().position(|(k, _)| *k == name);
        if let Some(i) = found {
            self.attr_used[i] = true;
        }
        if same {
            if let Some(i) = found {
                let (k, v) = self.base_attrs[i];
                self.attrs.push(AttrOut::Base(k, v));
            }
            return;
        }
        if found.is_none() && new.is_none() {
            return;
        }
        self.changed = true;
        self.head_changed = true;
        if let Some(v) = new {
            self.attrs.push(AttrOut::New(name.to_string(), v));
        }
    }

    fn drop_attr(&mut self, name: &str) {
        if let Some(i) = self.base_attrs.iter().position(|(k, _)| *k == name) {
            self.attr_used[i] = true;
            self.changed = true;
            self.head_changed = true;
        }
    }

    fn base_rank(&self, i: usize) -> Rank {
        let (span, name) = &self.base_kids[i];
        let scale = if self.store == Some(Store::Control) && matches!(*name, "gaps" | "circle-gaps")
        {
            sub_int(self.text, span, "scale").unwrap_or(0)
        } else {
            0
        };
        self.rank_of(name, scale)
    }

    fn keep_kid(&mut self, i: usize) {
        self.kid_used[i] = true;
        let r = self.base_rank(i);
        let t = &self.text[self.base_kids[i].0.clone()];
        self.kids.push((r, KidOut::Base(t)));
    }

    /// The children named `names`: the base ones if the value is the same, else `new`.
    fn kids(&mut self, names: &[&str], same: bool, new: Vec<Element>) {
        let mut found = false;
        for i in 0..self.base_kids.len() {
            if !self.kid_used[i] && names.contains(&self.base_kids[i].1) {
                found = true;
                if same {
                    self.keep_kid(i);
                } else {
                    self.kid_used[i] = true;
                }
            }
        }
        if same || (!found && new.is_empty()) {
            return;
        }
        self.changed = true;
        for e in new {
            self.push(e);
        }
    }

    /// The first base child named `name` not yet decided on.
    fn find_kid(&self, name: &str) -> Option<usize> {
        (0..self.base_kids.len()).find(|&i| !self.kid_used[i] && self.base_kids[i].1 == name)
    }

    fn drop_kid(&mut self, i: usize) {
        self.kid_used[i] = true;
        self.changed = true;
    }

    fn replace_kid(&mut self, i: usize, text: String) {
        let r = self.base_rank(i);
        self.kid_used[i] = true;
        self.changed = true;
        self.kids.push((r, KidOut::Text(text)));
    }

    fn push(&mut self, e: Element) {
        let scale = e
            .attrs
            .iter()
            .find(|(k, _)| k == "scale")
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0);
        self.changed = true;
        self.kids
            .push((self.rank_of(e.name, scale), KidOut::New(e)));
    }

    /// The element as text from its `<` to its last `>`, or `None` if nothing changed.
    fn finish(mut self, name: &str, depth: usize, style: &Style) -> Option<String> {
        if !self.changed {
            return None;
        }
        for i in 0..self.base_attrs.len() {
            if !self.attr_used[i] {
                let (k, v) = self.base_attrs[i];
                self.attrs.push(AttrOut::Base(k, v));
            }
        }
        for i in 0..self.base_kids.len() {
            if !self.kid_used[i] {
                self.keep_kid(i);
            }
        }
        self.kids.sort_by_key(|(r, _)| *r);
        let newline = style.newline.as_str();
        let indent = |s: &mut String, d: usize| {
            for _ in 0..d {
                s.push_str(&style.indent);
            }
        };
        let mut s = String::new();
        if !self.head_changed && !self.head.ends_with("/>") && !self.kids.is_empty() {
            s.push_str(self.head);
        } else {
            s.push('<');
            s.push_str(name);
            for a in &self.attrs {
                s.push(' ');
                match a {
                    AttrOut::Base(k, v) => {
                        s.push_str(k);
                        s.push_str("=\"");
                        s.push_str(&v.replace('"', "&quot;"));
                    }
                    AttrOut::New(k, v) => {
                        s.push_str(k);
                        s.push_str("=\"");
                        escape_attr(&mut s, v);
                    }
                }
                s.push('"');
            }
            if self.kids.is_empty() {
                s.push_str(" />");
                return Some(s);
            }
            s.push('>');
        }
        s.push_str(newline);
        for (_, k) in &self.kids {
            match k {
                KidOut::Base(t) => {
                    indent(&mut s, depth + 1);
                    s.push_str(t);
                    s.push_str(newline);
                }
                KidOut::Text(t) => {
                    indent(&mut s, depth + 1);
                    s.push_str(t);
                    s.push_str(newline);
                }
                KidOut::New(e) => write_element(&mut s, e, depth + 1, style),
            }
        }
        indent(&mut s, depth);
        s.push_str("</");
        s.push_str(name);
        s.push('>');
        Some(s)
    }
}

/// The course `o` has an `<options>` child without a `description-kind` (or with an empty one), which
/// `EventDBUtil.ReadDescriptionKindAttribute` refuses.
fn options_lack_description_kind(text: &str, o: &Object<'_>) -> Result<bool, PpenWriteError> {
    let m = Merge::object(text, o);
    let Some(i) = m.find_kid("options") else {
        return Ok(false);
    };
    let s = Merge::sub(text, &m.base_kids[i].0)?;
    Ok(!s
        .base_attrs
        .iter()
        .any(|(k, v)| *k == "description-kind" && !v.is_empty()))
}

/// The text element at `span` of `text` with its start tag (and so its attributes) kept and `content` as its
/// text.
fn with_text(text: &str, span: &Span, name: &str, content: &str) -> Result<String, PpenWriteError> {
    let s = sub(text, span.clone())?;
    let head = &text[s.head];
    let mut out = match head.strip_suffix("/>") {
        Some(open) => format!("{}>", open.trim_end()),
        None => head.to_string(),
    };
    escape_text(&mut out, content);
    out.push_str("</");
    out.push_str(name);
    out.push('>');
    Ok(out)
}

fn attr_of(e: &Element, name: &str) -> Option<String> {
    e.attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.clone())
}

/// The children of a built element, by name.
struct Kids(Vec<Element>);

impl Kids {
    fn of(e: Element) -> Kids {
        Kids(match e.body {
            Body::Children(c) => c
                .into_iter()
                .filter_map(|c| match c {
                    Child::Element(e) => Some(e),
                    Child::Raw(_) => None,
                })
                .collect(),
            Body::Empty | Body::Text(_) | Body::Lines(_) => Vec::new(),
        })
    }

    fn take(&mut self, name: &str) -> Vec<Element> {
        let (a, b) = std::mem::take(&mut self.0)
            .into_iter()
            .partition(|e| e.name == name);
        self.0 = b;
        a
    }
}

/// What the patch does to one base object.
enum Edit {
    Drop,
    Replace(String),
}

struct Patch<'a> {
    ev: &'a RawEvent,
    variations: &'a [VariationCourse],
    /// The course data of each variation course as a course without stops.
    var_data: Vec<Course<RawPoint>>,
    /// Per variation course: the ids of its course-controls by node.
    var_cc_ids: Vec<Vec<u32>>,
    /// Per variation course: its `order`, and whether that is the base value.
    var_orders: Vec<(usize, bool)>,
    styles: &'a SpecialStyles,
    /// What the model leaves out, and what the base file has of it.
    extras: &'a PpenExtras,
    base_extras: &'a PpenExtras,
    /// The standard of the descriptions the patch writes: the extras' or the file's.
    standard: String,
    /// The `<event>` element as the patch writes it, if it changes.
    event_edit: Option<String>,
    v: &'a View<'a>,
    m: Matches,
    plan: Plan<'a>,
    style: &'a Style,
    /// Per event course: the ids of its course-controls in stop order.
    cc_ids: Vec<Vec<u32>>,
    /// Per event course: its `order`, and whether that is the base value.
    orders: Vec<(usize, bool)>,
    /// New `order` of kept base courses, when the courses are numbered anew.
    kept_orders: HashMap<usize, usize>,
    /// Base objects (indices into `st.controls`, `st.courses`, `st.specials`) the event matched.
    matched_controls: HashSet<usize>,
    matched_courses: HashSet<usize>,
    matched_specials: HashSet<usize>,
    deleted_controls: HashSet<usize>,
    deleted_courses: HashSet<usize>,
    deleted_specials: HashSet<usize>,
    /// Base course-controls of matched or deleted courses that the output no longer has.
    deleted_ccs: Vec<i64>,
    edits: BTreeMap<usize, Edit>,
    inserts: BTreeMap<Store, Vec<String>>,
    /// The length of the output with the edits and inserts so far.
    size: usize,
    next_leg: NextId,
    /// Kept base courses, by base control id: the courses that visit the control, with their circle-gap
    /// scale (indices into `st.courses`).
    kept_visits: HashMap<i64, Vec<(i64, usize)>>,
    /// Kept base courses, by pair of base control ids: the first course that runs the leg.
    kept_legs: HashMap<(i64, i64), usize>,
}

impl<'a> Patch<'a> {
    fn new(
        ev: &'a RawEvent,
        variations: &'a [VariationCourse],
        styles: &'a SpecialStyles,
        extras: &'a PpenExtras,
        base_extras: &'a PpenExtras,
        v: &'a View<'a>,
        options: &PatchOptions,
    ) -> Result<Patch<'a>, PpenWriteError> {
        let st = v.st;
        let delete = &options.delete;
        let m = match_objects(ev, variations, v, options.ids_from_base)?;
        let given = |ids: Vec<Option<u32>>| -> Vec<Option<u32>> {
            ids.into_iter().map(|i| i.filter(|_| m.trusted)).collect()
        };
        let base_ids =
            |objs: &[usize]| -> Vec<i64> { objs.iter().map(|&i| v.object(i).id).collect() };
        let ids = AssignedIds {
            controls: patch_ids(
                &given(ev.controls.iter().map(|c| c.id).collect()),
                &m.controls
                    .iter()
                    .map(|b| b.map(|b| st.controls[b].id))
                    .collect::<Vec<_>>(),
                &base_ids(&v.control_objs),
                "control",
            )?,
            courses: Vec::new(),
            variation_courses: Vec::new(),
            specials: patch_ids(
                &given(ev.specials.iter().map(Special::id).collect()),
                &m.specials
                    .iter()
                    .map(|b| b.map(|b| v.object(v.special_objs[b]).id))
                    .collect::<Vec<_>>(),
                &base_ids(&v.special_objs),
                "special object",
            )?,
        };

        let mut ids = ids;
        ids.courses = patch_ids(
            &given(
                ev.courses
                    .iter()
                    .map(|c| c.id)
                    .chain(variations.iter().map(|c| c.id))
                    .collect(),
            ),
            &m.courses
                .iter()
                .chain(&m.variations)
                .map(|b| b.map(|b| st.courses[b].id))
                .collect::<Vec<_>>(),
            &base_ids(&v.course_objs),
            "course",
        )?;
        ids.variation_courses = ids.courses.split_off(ev.courses.len());

        // Deleted courses first: the course lists of special objects must not name them.
        let matched_courses: HashSet<usize> = m
            .courses
            .iter()
            .chain(&m.variations)
            .flatten()
            .copied()
            .collect();
        let mut deleted_courses = HashSet::new();
        for &id in &delete.courses {
            let &bi = v.course_by_id.get(&i64::from(id)).ok_or_else(|| {
                PpenWriteError::Invalid(format!(
                    "course id {id} is to be deleted, but the base file has none"
                ))
            })?;
            if matched_courses.contains(&bi) {
                return Err(PpenWriteError::Invalid(format!(
                    "course {} (id {id}) is to be deleted, but the event has it",
                    v.course_label(bi)
                )));
            }
            if v.chains[bi].is_none() {
                return Err(PpenWriteError::Unsupported(format!(
                    "course {} (id {id}) has forks or loops (Purple Pen variations); the patch does not \
                     delete those",
                    v.course_label(bi)
                )));
            }
            deleted_courses.insert(bi);
        }
        let kept_courses: Vec<usize> = (0..st.courses.len())
            .filter(|bi| !matched_courses.contains(bi) && !deleted_courses.contains(bi))
            .collect();

        // The item scaling the file will have: the circle gaps of the event's courses are keyed by it.
        let new_scaling = extras
            .event
            .appearance
            .as_ref()
            .and_then(|a| a.scale_sizes)
            .unwrap_or(st.item_scaling);
        let map_issue = ev
            .controls
            .iter()
            .zip(&m.controls)
            .enumerate()
            .map(|(i, (c, b))| {
                b.is_some_and(|b| is_map_issue(c, &st.controls[b]))
                    || wants_map_issue(c, extras.controls.get(&i))
            })
            .collect();
        let kept_symbols = ev
            .controls
            .iter()
            .zip(&m.controls)
            .map(|(c, b)| b.and_then(|b| kept_symbol(c, &st.controls[b], &v.reader.controls[b])))
            .collect();
        let other_courses = kept_courses
            .iter()
            .filter_map(|&bi| {
                let pc = &st.courses[bi];
                u32::try_from(pc.id).ok().map(|id| (pc.name.as_str(), id))
            })
            .collect();
        let plan = Plan::new(
            ev,
            variations,
            Frame {
                ids,
                map_scale: st.map_scale,
                item_scaling: new_scaling,
                map_issue,
                kept_symbols,
                other_courses,
            },
        )?;

        // Course-controls: a matched course keeps its own in chain order.
        let mut next_cc = NextId {
            last: max_id(v.cc_objs.keys().copied()),
            what: "course-control",
        };
        let mut cc_ids = Vec::with_capacity(ev.courses.len());
        let mut deleted_ccs = Vec::new();
        for (ei, c) in ev.courses.iter().enumerate() {
            let chain: &[i64] = m.courses[ei]
                .and_then(|bi| v.chains[bi].as_deref())
                .unwrap_or(&[]);
            let mut ids = Vec::with_capacity(c.stops.len());
            for si in 0..c.stops.len() {
                ids.push(match chain.get(si) {
                    Some(&id) => u32::try_from(id).unwrap_or(0),
                    None => next_cc.take()?,
                });
            }
            deleted_ccs.extend(chain.iter().skip(c.stops.len()));
            cc_ids.push(ids);
        }
        for &bi in &deleted_courses {
            deleted_ccs.extend(v.chains[bi].iter().flatten());
        }
        // A variation course keeps the course-control of a node that names one of its base course.
        let mut var_cc_ids = Vec::with_capacity(variations.len());
        let mut var_base_ccs: Vec<i64> = Vec::new();
        for (vi, c) in variations.iter().enumerate() {
            let base: Vec<i64> = m.variations[vi]
                .map(|bi| v.graph_ccs(bi))
                .unwrap_or_default();
            let mut kept = HashSet::new();
            let mut ids = Vec::with_capacity(c.nodes().len());
            for node in c.nodes() {
                ids.push(if base.contains(&node.cc) && kept.insert(node.cc) {
                    u32::try_from(node.cc).unwrap_or(0)
                } else {
                    next_cc.take()?
                });
            }
            deleted_ccs.extend(base.iter().filter(|id| !kept.contains(id)));
            var_base_ccs.extend(&base);
            var_cc_ids.push(ids);
        }

        // Controls the output still visits: the event's stops, and the course-controls left as they are.
        let mut rewritten: HashSet<i64> = deleted_ccs.iter().copied().collect();
        for bi in m.courses.iter().flatten() {
            rewritten.extend(v.chains[*bi].iter().flatten());
        }
        rewritten.extend(&var_base_ccs);
        let mut visited: HashSet<i64> = st
            .ccs
            .iter()
            .filter(|(id, _)| !rewritten.contains(id))
            .map(|(_, cc)| cc.control)
            .collect();
        for stops in plan.stop_controls.iter().chain(&plan.var_controls) {
            visited.extend(stops.iter().map(|&ci| i64::from(plan.ids.controls[ci])));
        }
        let matched_controls: HashSet<usize> = m.controls.iter().flatten().copied().collect();
        let mut deleted_controls = HashSet::new();
        for &id in &delete.controls {
            let &bi = v.control_by_id.get(&i64::from(id)).ok_or_else(|| {
                PpenWriteError::Invalid(format!(
                    "control id {id} is to be deleted, but the base file has none"
                ))
            })?;
            let code = &v.reader.controls[bi].code;
            if matched_controls.contains(&bi) {
                return Err(PpenWriteError::Invalid(format!(
                    "control {code} (id {id}) is to be deleted, but the event has it"
                )));
            }
            if visited.contains(&i64::from(id)) {
                return Err(PpenWriteError::Invalid(format!(
                    "control {code} (id {id}) is to be deleted, but a course still visits it"
                )));
            }
            deleted_controls.insert(bi);
        }
        let matched_specials: HashSet<usize> = m.specials.iter().flatten().copied().collect();
        let mut deleted_specials = HashSet::new();
        for &id in &delete.specials {
            let &bi = v.special_by_id.get(&i64::from(id)).ok_or_else(|| {
                PpenWriteError::Invalid(format!(
                    "special object id {id} is to be deleted, but the base file has none"
                ))
            })?;
            if matched_specials.contains(&bi) {
                return Err(PpenWriteError::Invalid(format!(
                    "special object id {id} is to be deleted, but the event has it"
                )));
            }
            deleted_specials.insert(bi);
        }

        // Course order: kept while the event keeps the base order, else 1..n.
        let base_rank = |bi: usize| {
            let o = st.courses[bi].order;
            (if o <= 0 { i64::MAX } else { o }, bi)
        };
        let sequence = course_sequence(ev.courses.len(), variations);
        let seq_matches: Vec<Option<usize>> = sequence
            .iter()
            .map(|e| match *e {
                Entry::Course(i) => m.courses[i],
                Entry::Variation(i) => m.variations[i],
            })
            .collect();
        let mut last = None;
        let mut new_seen = false;
        let mut in_order = true;
        for b in &seq_matches {
            match b {
                Some(bi) => {
                    let r = base_rank(*bi);
                    in_order &= !new_seen && last.is_none_or(|l| l < r);
                    last = Some(r);
                }
                None => new_seen = true,
            }
        }
        let mut seq_orders = Vec::with_capacity(sequence.len());
        let mut kept_orders = HashMap::new();
        if in_order {
            let mut next = st.courses.iter().map(|c| c.order).max().unwrap_or(0).max(0);
            for b in &seq_matches {
                seq_orders.push(match b {
                    Some(bi) => (usize::try_from(st.courses[*bi].order).unwrap_or(0), true),
                    None => {
                        // Purple Pen keeps the order as an `int`.
                        next = next
                            .checked_add(1)
                            .filter(|n| *n <= i64::from(i32::MAX))
                            .ok_or_else(|| {
                                PpenWriteError::Limit(format!(
                                    "no course order left below {}",
                                    i32::MAX
                                ))
                            })?;
                        (usize::try_from(next).unwrap_or(0), false)
                    }
                });
            }
        } else {
            let mut n = 0usize;
            for b in &seq_matches {
                n += 1;
                seq_orders.push((n, b.is_some_and(|bi| st.courses[bi].order == n as i64)));
            }
            let mut kept = kept_courses.clone();
            kept.sort_by_key(|&bi| base_rank(bi));
            for bi in kept {
                n += 1;
                if st.courses[bi].order != n as i64 {
                    kept_orders.insert(bi, n);
                }
            }
        }
        let mut orders = vec![(0, false); ev.courses.len()];
        let mut var_orders = vec![(0, false); variations.len()];
        for (e, o) in sequence.iter().zip(seq_orders) {
            match *e {
                Entry::Course(i) => orders[i] = o,
                Entry::Variation(i) => var_orders[i] = o,
            }
        }

        let next_leg = NextId {
            last: max_id(v.leg_pairs.iter().map(|(i, _)| v.object(*i).id)),
            what: "leg",
        };

        // What the kept courses draw from the shared stores: legs per pair of controls, circle gaps per
        // control and scale. Each course is walked along `next` from `first`; branches of a variation course
        // are not followed.
        let mut kept_visits: HashMap<i64, Vec<(i64, usize)>> = HashMap::new();
        let mut kept_legs: HashMap<(i64, i64), usize> = HashMap::new();
        for &bi in &kept_courses {
            let pc = &st.courses[bi];
            let key = gap_key(st.item_scaling, st.map_scale, pc.print_scale);
            let mut seen = HashSet::new();
            let mut prev: Option<i64> = None;
            let mut next = pc.first;
            while let Some(id) = next {
                let Some(cc) = st.ccs.get(&id).filter(|_| seen.insert(id)) else {
                    break;
                };
                kept_visits.entry(cc.control).or_default().push((key, bi));
                if let Some(p) = prev {
                    kept_legs.entry((p, cc.control)).or_insert(bi);
                }
                prev = Some(cc.control);
                next = cc.next;
            }
        }
        if new_scaling != st.item_scaling {
            // Purple Pen looks the gaps of a course up under the key of the new scaling, so a course the
            // patch does not rewrite would lose its gaps.
            for (id, visits) in &kept_visits {
                let Some(&ci) = v.control_by_id.get(id) else {
                    continue;
                };
                if let Some((key, bi)) = visits
                    .iter()
                    .find(|(key, _)| !v.rules.gaps_at(&st.controls[ci], *key).is_empty())
                {
                    return Err(PpenWriteError::Unsupported(format!(
                        "the item scaling changes, but course {} of the base file, which the event does not \
                         mention, has circle gaps at 1:{key}; Purple Pen would no longer find them",
                        v.course_label(*bi)
                    )));
                }
            }
        }
        let standard = extras
            .event
            .description_standard
            .clone()
            .unwrap_or_else(|| v.standard.clone());
        let var_data = variations.iter().map(course_data).collect();
        Ok(Patch {
            variations,
            var_data,
            var_cc_ids,
            var_orders,
            styles,
            extras,
            base_extras,
            standard,
            event_edit: None,
            ev,
            v,
            m,
            plan,
            style: &v.base.style,
            cc_ids,
            orders,
            kept_orders,
            matched_controls,
            matched_courses,
            matched_specials,
            deleted_controls,
            deleted_courses,
            deleted_specials,
            deleted_ccs,
            edits: BTreeMap::new(),
            inserts: BTreeMap::new(),
            size: v.text.len(),
            next_leg,
            kept_visits,
            kept_legs,
        })
    }

    /// Records what happens to base object `obj`, and fails as soon as the output grows past the limit.
    fn edit(&mut self, obj: usize, e: Edit) -> Result<(), PpenWriteError> {
        let old = match self.edits.get(&obj) {
            Some(Edit::Replace(t)) => t.len(),
            Some(Edit::Drop) => 0,
            None => self.v.object(obj).span.len(),
        };
        let new = match &e {
            Edit::Replace(t) => t.len(),
            Edit::Drop => 0,
        };
        self.size = self.size.saturating_sub(old).saturating_add(new);
        self.edits.insert(obj, e);
        self.check_size()
    }

    fn check_size(&self) -> Result<(), PpenWriteError> {
        if self.size > MAX_COURSE_FILE_BYTES {
            return Err(PpenWriteError::Limit(format!(
                "the file would be larger than {} MiB",
                MAX_COURSE_FILE_BYTES / (1024 * 1024)
            )));
        }
        Ok(())
    }

    fn replace(&mut self, obj: usize, merged: Option<String>) -> Result<(), PpenWriteError> {
        if let Some(t) = merged {
            let o = self.v.object(obj);
            let lead = &self.v.text[o.span.start..o.head.start];
            let t = format!("{lead}{t}");
            self.edit(obj, Edit::Replace(t))?;
        }
        Ok(())
    }

    fn insert(&mut self, store: Store, e: &Element) -> Result<(), PpenWriteError> {
        let newline = self.style.newline.as_str();
        let mut s = newline.to_string();
        write_element(&mut s, e, 1, self.style);
        s.truncate(s.len() - newline.len());
        self.size = self.size.saturating_add(s.len());
        self.inserts.entry(store).or_default().push(s);
        self.check_size()
    }

    fn write(mut self) -> Result<Written, PpenWriteError> {
        self.event_settings()?;
        self.controls()?;
        self.courses()?;
        self.legs()?;
        self.specials()?;
        let kept = self.kept();
        self.assemble(kept)
    }

    /// The settings of `<event>` that the extras name. Every attribute and child the extras do not name is
    /// carried as the file has it.
    fn event_settings(&mut self) -> Result<(), PpenWriteError> {
        let x = &self.extras.event;
        if *x == EventExtras::default() {
            return Ok(());
        }
        let v = self.v;
        if v.base.event.is_empty() {
            return Err(PpenWriteError::Unsupported(
                "the base file has no event element to take the event settings".into(),
            ));
        }
        let mut m = Merge::event(v.text, &v.base.event)?;
        m.attr("id", true, None);
        let style = self.style;
        let appearance = x.appearance.as_ref();
        let (mut look, drops) = match appearance {
            Some(a) => extras_out::appearance_attrs(a)?,
            None => (Vec::new(), &[][..]),
        };
        // The flag says the gaps are keyed by the scaling. Only a patch that rewrites the keys (a new
        // scaling) may set it; a file that keeps its scaling keeps its flag as it is.
        if appearance.and_then(|a| a.scale_sizes) == Some(self.v.st.item_scaling) {
            look.retain(|(name, _)| *name != "scale-sizes-circle-gaps");
        }
        let standard: Attrs = x
            .description_standard
            .iter()
            .map(|s| ("description", s.clone()))
            .collect();
        let descriptions = extras_out::descriptions_attrs(
            x.description_lang.as_deref(),
            appearance.and_then(|a| a.descriptions_purple),
        )?;
        let ocad: Attrs = appearance
            .and_then(|a| a.ocad_overprint)
            .map(|b| ("overprint-colors", b.to_string()))
            .into_iter()
            .collect();
        let card = x
            .punch_card
            .as_ref()
            .map(extras_out::punch_card_attrs)
            .unwrap_or_default();
        for (name, attrs, drops) in [
            ("standards", standard, &[][..]),
            ("punch-card", card, &[][..]),
            ("course-appearance", look, drops),
            ("descriptions", descriptions, &[][..]),
            ("ocad", ocad, &[][..]),
        ] {
            merge_element(&mut m, name, attrs, drops, style)?;
        }
        if let Some(list) = &x.symbol_texts {
            let base = self
                .base_extras
                .event
                .symbol_texts
                .clone()
                .unwrap_or_default();
            let at: Vec<usize> = (0..m.base_kids.len())
                .filter(|&i| m.base_kids[i].1 == "custom-symbol-text")
                .collect();
            if at.len() != base.len() {
                return Err(mismatch());
            }
            let mut taken = vec![false; base.len()];
            for d in list {
                let same = (0..base.len()).find(|&j| !taken[j] && base[j].iof_ref == d.iof_ref);
                match same {
                    Some(j) if base[j] == *d => {
                        taken[j] = true;
                        m.keep_kid(at[j]);
                    }
                    Some(j) => {
                        taken[j] = true;
                        match merge_symbol(&m, at[j], &base[j], d, style)? {
                            Some(t) => m.replace_kid(at[j], t),
                            None => {
                                m.drop_kid(at[j]);
                                m.push(extras_out::symbol_element(d)?);
                            }
                        }
                    }
                    None => m.push(extras_out::symbol_element(d)?),
                }
            }
            for (j, t) in taken.iter().enumerate() {
                if !t {
                    m.drop_kid(at[j]);
                }
            }
        }
        if let Some(t) = m.finish("event", 1, style) {
            let old = v.base.event.len();
            self.size = self.size.saturating_sub(old).saturating_add(t.len());
            self.check_size()?;
            self.event_edit = Some(t);
        }
        Ok(())
    }

    /// The circle-gap scales `EventDB.FixControlPointGaps` fills from old gaps: the map scale and the print
    /// scale of every course of the output.
    fn fix_keys(&self) -> BTreeSet<i64> {
        let st = self.v.st;
        let mut keys = BTreeSet::new();
        if let Some(s) = st.map_scale {
            keys.insert(s.round() as i64);
        }
        for c in &self.ev.courses {
            keys.insert(
                c.print_scale_hint
                    .map_or(DEFAULT_PRINT_SCALE, f64::from)
                    .round() as i64,
            );
        }
        for c in self.variations {
            keys.insert(
                c.print_scale_hint
                    .map_or(DEFAULT_PRINT_SCALE, f64::from)
                    .round() as i64,
            );
        }
        for (bi, pc) in st.courses.iter().enumerate() {
            if !self.matched_courses.contains(&bi) && !self.deleted_courses.contains(&bi) {
                keys.insert(pc.print_scale.unwrap_or(DEFAULT_PRINT_SCALE).round() as i64);
            }
        }
        keys
    }

    fn controls(&mut self) -> Result<(), PpenWriteError> {
        let fix_keys = self.fix_keys();
        for ei in 0..self.ev.controls.len() {
            let ec = &self.ev.controls[ei];
            let id = self.plan.ids.controls[ei];
            let gaps = &self.plan.circle_gaps[ei];
            let Some(bi) = self.m.controls[ei] else {
                let e = control_element(
                    ec,
                    id,
                    gaps,
                    &self.standard,
                    wants_map_issue(ec, self.extras.controls.get(&ei)),
                    self.extras.controls.get(&ei),
                )?;
                self.insert(Store::Control, &e)?;
                continue;
            };
            let v = self.v;
            let (pc, rc) = (&v.st.controls[bi], &v.reader.controls[bi]);
            // The extras turn a start into a map issue point (and move one in its leg).
            let wants_issue = wants_map_issue(ec, self.extras.controls.get(&ei));
            let converts = wants_issue && pc.kind != PKind::MapIssue;
            let same_kind = kind_code(ec.kind) == pkind_code(pc.kind) && !converts;
            let same_code = match (ec.kind == ControlKind::Control, pc.kind == PKind::Normal) {
                (true, true) => rc.code == ec.code,
                (false, false) => true,
                _ => false,
            };
            let same_location = match (&ec.position, &rc.position) {
                (Some(a), Some(b)) => same_points(std::slice::from_ref(a), std::slice::from_ref(b)),
                (None, None) => true,
                _ => false,
            };
            // A map issue point keeps its kind (the model reads it as a start) and so its one description box.
            let map_issue = is_map_issue(ec, pc) || wants_issue;
            let same_place = !wants_issue
                || (!converts
                    && self.base_extras.controls.get(&bi).and_then(|x| x.map_issue)
                        == self.extras.controls.get(&ei).and_then(|x| x.map_issue));
            // A finish, crossing point or map issue point keeps the base's symbol when the event gives none,
            // and gets Purple Pen's symbol for a new control when the base has none either (as the 0.4.1
            // writer wrote it): Purple Pen fails on such a control once the file is open.
            let one_symbol = directive_symbols(ec.kind, map_issue).is_some();
            let same_description = if kept_symbol(ec, pc, rc).is_some() {
                true
            } else if converts {
                // The six columns of a start do not fit a map issue point.
                false
            } else if one_symbol
                && symbol_of(&ec.description).is_none()
                && symbol_of(&rc.description).is_none()
            {
                false
            } else {
                ec.description == rc.description
            };
            let rules = &v.rules;
            let changed_gaps: BTreeMap<i64, &[(f64, f64)]> = gaps
                .iter()
                .filter(|(k, (g, _))| !same_ranges(rules.gaps_at(pc, **k), g))
                .map(|(k, (g, _))| (*k, *g))
                .collect();
            // An entry of the extras is the whole truth for its control; without one the file's stay.
            let entry = self.extras.controls.get(&ei);
            let none = ControlExtras::default();
            let was = self.base_extras.controls.get(&bi).unwrap_or(&none);
            let (same_punch, same_text, same_lines) = match entry {
                Some(x) => (
                    x.punch == was.punch,
                    x.description_text == was.description_text,
                    (&x.text_before, &x.text_after) == (&was.text_before, &was.text_after),
                ),
                None => (true, true, true),
            };
            if same_kind
                && same_code
                && same_location
                && same_description
                && changed_gaps.is_empty()
                && same_punch
                && same_text
                && same_lines
                && same_place
            {
                continue;
            }
            // Circle gaps are per control and scale: a kept course at the same scale would change too.
            for k in changed_gaps.keys() {
                if let Some(&(_, kept)) = self
                    .kept_visits
                    .get(&pc.id)
                    .and_then(|l| l.iter().find(|(key, _)| key == k))
                {
                    return Err(PpenWriteError::SharedCircleGaps {
                        control: ec.code.clone(),
                        scale: *k,
                        first: v.course_label(kept).to_string(),
                        second: gaps[k].1.to_string(),
                    });
                }
            }
            let full = control_element(ec, id, &BTreeMap::new(), &self.standard, map_issue, entry)?;
            let obj = v.control_objs[bi];
            let mut m = Merge::object(v.text, v.object(obj));
            m.attr("id", true, None);
            m.attr("kind", same_kind, attr_of(&full, "kind"));
            if wants_issue {
                m.attr(
                    "map-issue-location",
                    same_place,
                    attr_of(&full, "map-issue-location"),
                );
            }
            if ec.kind == ControlKind::CrossingPoint {
                // Required on a crossing point; one of the base stays.
                let has = m.base_attrs.iter().any(|(k, _)| *k == "orientation");
                m.attr("orientation", has, attr_of(&full, "orientation"));
            }
            let mut kids = Kids::of(full);
            m.kids(&["code"], same_code, kids.take("code"));
            m.kids(&["location"], same_location, kids.take("location"));
            m.kids(&["description"], same_description, kids.take("description"));
            m.kids(&["punch-pattern"], same_punch, kids.take("punch-pattern"));
            m.kids(
                &["description-text"],
                same_text,
                kids.take("description-text"),
            );
            m.kids(
                &["description-text-line"],
                same_lines,
                kids.take("description-text-line"),
            );
            if !changed_gaps.is_empty() {
                // Changed scales replace their `gaps` and `circle-gaps`; old gaps for every scale (the `gaps`
                // attribute) become explicit entries where Purple Pen would put them on load.
                let old = pc.gaps.get(&0);
                let mut write = changed_gaps;
                if let Some(old) = old {
                    m.drop_attr("gaps");
                    for k in &fix_keys {
                        write.entry(*k).or_insert(old.as_slice());
                        if write.len() > MAX_GAP_SCALES {
                            return Err(PpenWriteError::Limit(format!(
                                "circle gaps for more than {MAX_GAP_SCALES} scales at control {}",
                                ec.code
                            )));
                        }
                    }
                }
                for i in 0..m.base_kids.len() {
                    let (span, name) = &m.base_kids[i];
                    if !m.kid_used[i] && matches!(*name, "gaps" | "circle-gaps") {
                        let k = sub_int(v.text, span, "scale").unwrap_or(0);
                        if write.contains_key(&k) || (old.is_some() && k == 0) {
                            m.drop_kid(i);
                        }
                    }
                }
                let what = format!("control {}", ec.code);
                for (k, g) in write {
                    if !g.is_empty() {
                        m.push(circle_gaps_element(k, g, &what)?);
                    }
                }
            }
            let merged = m.finish(Store::Control.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        // Kept finishes, crossing points and map issue points without a symbol get Purple Pen's symbol for a
        // new control, as matched ones do. (Claude's call: such a file never opened in Purple Pen, so no user
        // edit is lost.)
        let v = self.v;
        for bi in 0..v.st.controls.len() {
            if self.matched_controls.contains(&bi) || self.deleted_controls.contains(&bi) {
                continue;
            }
            let pc = &v.st.controls[bi];
            let symbols = match pc.kind {
                PKind::Finish => directive_symbols(ControlKind::Finish, false),
                PKind::CrossingPoint => directive_symbols(ControlKind::CrossingPoint, false),
                PKind::MapIssue => directive_symbols(ControlKind::Start, true),
                _ => None,
            };
            let Some(symbols) = symbols else { continue };
            if symbol_of(&v.reader.controls[bi].description).is_some() {
                continue;
            }
            let obj = v.control_objs[bi];
            let mut m = Merge::object(v.text, v.object(obj));
            m.kids(&["description"], false, vec![directive_element(symbols[0])]);
            let merged = m.finish(Store::Control.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        for bi in self.deleted_controls.clone() {
            self.edit(self.v.control_objs[bi], Edit::Drop)?;
        }
        Ok(())
    }

    fn courses(&mut self) -> Result<(), PpenWriteError> {
        let v = self.v;
        for ei in 0..self.ev.courses.len() {
            let ec = &self.ev.courses[ei];
            let id = self.plan.ids.courses[ei];
            let first = self.cc_ids[ei].first().copied();
            let (order, same_order) = self.orders[ei];
            let base = self.m.courses[ei];
            self.course(ec, (id, first, order, same_order), base)?;
            let chain = base.and_then(|bi| v.chains[bi].as_deref()).unwrap_or(&[]);
            self.course_controls(ei, chain)?;
        }
        for vi in 0..self.variations.len() {
            let ec = self.var_data[vi].clone();
            let id = self.plan.ids.variation_courses[vi];
            let first = self.var_cc_ids[vi].first().copied();
            let (order, same_order) = self.var_orders[vi];
            let base = self.m.variations[vi];
            self.course(&ec, (id, first, order, same_order), base)?;
            self.variation_controls(vi, base)?;
        }
        for (&bi, &order) in &self.kept_orders.clone() {
            let obj = v.course_objs[bi];
            let mut m = Merge::object(v.text, v.object(obj));
            m.attr("order", false, Some(order.to_string()));
            let merged = m.finish(Store::Course.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        for bi in self.deleted_courses.clone() {
            self.edit(v.course_objs[bi], Edit::Drop)?;
        }
        for id in self.deleted_ccs.clone() {
            if let Some(&obj) = v.cc_objs.get(&id) {
                self.edit(obj, Edit::Drop)?;
            }
        }
        Ok(())
    }

    /// The `<course>` element of `ec` (id, first course-control, order, whether the order is the base's), merged
    /// into base course `base` or new.
    fn course(
        &mut self,
        ec: &Course<RawPoint>,
        (id, first, order, same_order): (u32, Option<u32>, usize, bool),
        base: Option<usize>,
    ) -> Result<(), PpenWriteError> {
        let v = self.v;
        let Some(bi) = base else {
            let e = course_element(ec, id, order, first)?;
            return self.insert(Store::Course, &e);
        };
        let pc = &v.st.courses[bi];
        let same_kind = pc.kind == ec.kind;
        let same_name = pc.name == ec.name;
        let same_title = pc.secondary_title == ec.secondary_title;
        let same_first_id = pc.first == first.map(i64::from);
        // The number counts only where the course has a first control.
        let same_number = first.is_none() || pc.first_number == ec.first_control_number;
        let same_first = same_first_id && same_number;
        let same_load = pc.load == ec.load;
        let same_hide = pc.hide_from_reports == ec.hide_from_reports;
        // A normal course's column means nothing and writes nothing, so a difference there rewrites the same text.
        let same_score_column = pc.score_column == ec.score_column;
        // Without `options/@print-scale` (or a hint) the scale is Purple Pen's default.
        let default_scale = DEFAULT_PRINT_SCALE as u32;
        let same_scale = pc.print_scale.map_or(Some(default_scale), scale)
            == Some(ec.print_scale_hint.unwrap_or(default_scale));
        let same_climb = f32o(pc.climb) == f32o(ec.climb_m);
        let same_length = f32o(pc.length) == f32o(ec.length_m);
        let obj = v.course_objs[bi];
        // A base `<options>` without `description-kind` (as the 0.4.0 writer wrote it) does not load in
        // Purple Pen, so it is repaired even when nothing else changed.
        let repair = options_lack_description_kind(v.text, v.object(obj))?;
        let same_options = same_scale
            && same_climb
            && same_length
            && same_load
            && same_hide
            && same_score_column
            && !repair;
        if !(same_kind && same_name && same_title && same_first && same_order && same_options) {
            let full = course_element(ec, id, order, first)?;
            let mut m = Merge::object(v.text, v.object(obj));
            m.attr("id", true, None);
            m.attr("kind", same_kind, attr_of(&full, "kind"));
            m.attr("order", same_order, attr_of(&full, "order"));
            let mut kids = Kids::of(full);
            // The name is merged like `first` and `options`: its attributes (`hide-variations-on-map`)
            // stay.
            let new_name = kids.take("name");
            match (same_name, m.find_kid("name")) {
                (true, _) => m.kids(&["name"], true, Vec::new()),
                (false, Some(i)) => {
                    let t = with_text(v.text, &m.base_kids[i].0, "name", &ec.name)?;
                    m.replace_kid(i, t);
                }
                (false, None) => m.kids(&["name"], false, new_name),
            }
            m.kids(
                &["secondary-title"],
                same_title,
                kids.take("secondary-title"),
            );
            let new_first = kids.take("first");
            match (same_first, m.find_kid("first"), first) {
                (true, _, _) => m.kids(&["first"], true, Vec::new()),
                (false, Some(i), Some(f)) => {
                    let mut s = Merge::sub(v.text, &m.base_kids[i].0)?;
                    s.attr("course-control", same_first_id, Some(f.to_string()));
                    s.attr(
                        "control-number",
                        same_number,
                        attr_of(&new_first[0], "control-number"),
                    );
                    if let Some(t) = s.finish("first", 2, self.style) {
                        m.replace_kid(i, t);
                    }
                }
                (false, Some(i), None) => m.drop_kid(i),
                (false, None, _) => m.kids(&["first"], false, new_first),
            }
            let new_options = kids.take("options");
            match (same_options, m.find_kid("options")) {
                (true, _) => m.kids(&["options"], true, Vec::new()),
                (false, Some(i)) => {
                    let built = new_options.first();
                    let get = |name: &str| built.and_then(|e| attr_of(e, name));
                    let mut s = Merge::sub(v.text, &m.base_kids[i].0)?;
                    // `print-scale` is required: never dropped, and added where the base lacks it.
                    let has_scale = s.base_attrs.iter().any(|(k, _)| *k == "print-scale");
                    let print_scale = ec.print_scale_hint.unwrap_or(default_scale).to_string();
                    s.attr("print-scale", same_scale && has_scale, Some(print_scale));
                    s.attr("climb", same_climb, get("climb"));
                    s.attr("load", same_load, get("load"));
                    s.attr("course-length", same_length, get("course-length"));
                    s.attr("hide-from-reports", same_hide, get("hide-from-reports"));
                    s.attr("score-column", same_score_column, get("score-column"));
                    // `description-kind` is required as well: the base's value stays, and one is
                    // added where the base lacks it (Purple Pen reads an empty value as missing).
                    let has_kind = s
                        .base_attrs
                        .iter()
                        .any(|(k, v)| *k == "description-kind" && !v.is_empty());
                    s.attr("description-kind", has_kind, get("description-kind"));
                    if let Some(t) = s.finish("options", 2, self.style) {
                        m.replace_kid(i, t);
                    }
                }
                (false, None) => m.kids(&["options"], false, new_options),
            }
            let merged = m.finish(Store::Course.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        Ok(())
    }

    /// The course-controls of event course `ei`; `chain` holds those of its base course.
    fn course_controls(&mut self, ei: usize, chain: &[i64]) -> Result<(), PpenWriteError> {
        let v = self.v;
        let course = &self.ev.courses[ei];
        for (si, stop) in course.stops.iter().enumerate() {
            let ci = self.plan.stop_controls[ei][si];
            let control = self.plan.ids.controls[ci];
            let exchange = exchange(stop, &self.ev.controls[ci]);
            let id = self.cc_ids[ei][si];
            let next = self.cc_ids[ei].get(si + 1).copied();
            let entry = self.extras.stops.get(&(ei, si));
            let Some(bid) = chain.get(si) else {
                let e = course_control_element(id, control, stop, exchange, next, entry)?;
                self.insert(Store::CourseControl, &e)?;
                continue;
            };
            let (Some(pcc), Some(&obj)) = (v.st.ccs.get(bid), v.cc_objs.get(bid)) else {
                return Err(mismatch());
            };
            let same_control = pcc.control == i64::from(control);
            let same_exchange = pcc.map_exchange == exchange;
            let same_flip = (pcc.map_flip && pcc.map_exchange) == stop.map_flip;
            let same_points = pcc.points == stop.points;
            let same_next = pcc.next == next.map(i64::from);
            let same_number = pcc.number_at.map(|o| (bits(o.dx_mm), bits(o.dy_mm)))
                == stop.number_text_at.map(|o| (bits(o.dx_mm), bits(o.dy_mm)));
            let same_lines = match (entry, self.m.courses[ei]) {
                (Some(x), Some(bc)) => {
                    let none = StopExtras::default();
                    let was = self.base_extras.stops.get(&(bc, si)).unwrap_or(&none);
                    x == was
                }
                (Some(x), None) => *x == StopExtras::default(),
                (None, _) => true,
            };
            if same_control
                && same_exchange
                && same_flip
                && same_points
                && same_next
                && same_number
                && same_lines
            {
                continue;
            }
            let full = course_control_element(id, control, stop, exchange, next, entry)?;
            let mut m = Merge::object(v.text, v.object(obj));
            m.attr("id", true, None);
            m.attr("control", same_control, attr_of(&full, "control"));
            m.attr(
                "map-exchange",
                same_exchange,
                attr_of(&full, "map-exchange"),
            );
            m.attr("map-flip", same_flip, attr_of(&full, "map-flip"));
            m.attr("points", same_points, attr_of(&full, "points"));
            let mut kids = Kids::of(full);
            m.kids(&["next"], same_next, kids.take("next"));
            m.kids(
                &["number-location"],
                same_number,
                kids.take("number-location"),
            );
            m.kids(
                &["description-text-line"],
                same_lines,
                kids.take("description-text-line"),
            );
            let merged = m.finish(Store::CourseControl.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        Ok(())
    }

    /// The course-controls of variation course `vi`; `base` is its course in the base file. A node that names a
    /// course-control of the base course keeps it and is merged; every other node is new.
    fn variation_controls(&mut self, vi: usize, base: Option<usize>) -> Result<(), PpenWriteError> {
        let v = self.v;
        let course: &'a VariationCourse = &self.variations[vi];
        let base_ids: HashSet<i64> = base
            .map(|bi| v.graph_ccs(bi))
            .unwrap_or_default()
            .into_iter()
            .collect();
        let ids = self.var_cc_ids[vi].clone();
        for (ni, node) in course.nodes().iter().enumerate() {
            let ci = self.plan.var_controls[vi][ni];
            let control = self.plan.ids.controls[ci];
            let exchange = exchange(&node.stop, &self.ev.controls[ci]);
            let id = ids[ni];
            let next = node.next.map(|n| ids[n]);
            let split = node.split.map(|si| {
                let s = &course.splits()[si];
                SplitOut {
                    kind: s.kind,
                    end: ids[s.end],
                    members: s.members.iter().map(|&m| ids[m]).collect(),
                }
            });
            let full = course_control_element_split(
                id,
                control,
                &node.stop,
                exchange,
                next,
                None,
                split.as_ref(),
            )?;
            let bid = i64::from(id);
            let (Some(pcc), Some(&obj)) = (
                v.st.ccs.get(&bid).filter(|_| base_ids.contains(&bid)),
                v.cc_objs.get(&bid),
            ) else {
                self.insert(Store::CourseControl, &full)?;
                continue;
            };
            let same_control = pcc.control == i64::from(control);
            let same_exchange = pcc.map_exchange == exchange;
            let same_flip = (pcc.map_flip && pcc.map_exchange) == node.stop.map_flip;
            let same_points = pcc.points == node.stop.points;
            let same_next = pcc.next == next.map(i64::from);
            let same_number = pcc.number_at.map(|o| (bits(o.dx_mm), bits(o.dy_mm)))
                == node
                    .stop
                    .number_text_at
                    .map(|o| (bits(o.dx_mm), bits(o.dy_mm)));
            let same_split = match (&pcc.split, &split) {
                (None, None) => true,
                (Some(b), Some(n)) => {
                    b.kind.as_deref()
                        == Some(match n.kind {
                            SplitKind::Fork => "fork",
                            SplitKind::Loop => "loop",
                        })
                        && b.end == Some(i64::from(n.end))
                        && b.members
                            .iter()
                            .copied()
                            .eq(n.members.iter().map(|m| i64::from(*m)))
                }
                _ => false,
            };
            if same_control
                && same_exchange
                && same_flip
                && same_points
                && same_next
                && same_number
                && same_split
            {
                continue;
            }
            let mut m = Merge::object(v.text, v.object(obj));
            m.attr("id", true, None);
            m.attr("control", same_control, attr_of(&full, "control"));
            m.attr("variation", same_split, attr_of(&full, "variation"));
            m.attr("variation-end", same_split, attr_of(&full, "variation-end"));
            m.attr(
                "map-exchange",
                same_exchange,
                attr_of(&full, "map-exchange"),
            );
            m.attr("map-flip", same_flip, attr_of(&full, "map-flip"));
            m.attr("points", same_points, attr_of(&full, "points"));
            let mut kids = Kids::of(full);
            m.kids(&["next"], same_next, kids.take("next"));
            m.kids(&["variation"], same_split, kids.take("variation"));
            m.kids(
                &["number-location"],
                same_number,
                kids.take("number-location"),
            );
            let merged = m.finish(Store::CourseControl.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        Ok(())
    }

    fn legs(&mut self) -> Result<(), PpenWriteError> {
        let v = self.v;
        for li in 0..self.plan.legs.len() {
            let u = &self.plan.legs[li];
            let (a, b) = (self.plan.ids.controls[u.from], self.plan.ids.controls[u.to]);
            let pair = (i64::from(a), i64::from(b));
            // One leg per pair of controls: a kept course on the same pair would change too.
            let shared = |patch: &Patch<'_>| -> Result<(), PpenWriteError> {
                match patch.kept_legs.get(&pair) {
                    Some(&kept) => Err(PpenWriteError::SharedLeg {
                        from: patch.ev.controls[u.from].code.clone(),
                        to: patch.ev.controls[u.to].code.clone(),
                        first: v.course_label(kept).to_string(),
                        second: u.course.to_string(),
                    }),
                    None => Ok(()),
                }
            };
            let (Some(&obj), Some(pleg)) = (v.leg_objs.get(&pair), v.st.legs.get(&pair)) else {
                if u.written() {
                    shared(self)?;
                    let id = self.next_leg.take()?;
                    let e = leg_element(id, a, b, &u.leg, u.flagging, u.part)?;
                    self.insert(Store::Leg, &e)?;
                }
                continue;
            };
            let base_marked = u.implied || pleg.flagging.as_deref() == Some("all");
            // The base's partial flagging, as the reader reads it: only on a leg that is no marked route.
            let base_kind = match pleg.flagging.as_deref() {
                Some("beginning-part") => Some(LegFlagKind::Beginning),
                Some("end-part") => Some(LegFlagKind::End),
                Some("map-issue-middle") => Some(LegFlagKind::IssuePointMiddle),
                _ => None,
            };
            let base_part = match (base_kind, pleg.flag_at) {
                (Some(kind), Some(at)) if !base_marked => Some(LegFlagPart { kind, at }),
                _ => None,
            };
            // The middle point of the marked route from a map issue point: an event that does not name it keeps the
            // file's.
            let issue_middle = u.from_issue && base_kind == Some(LegFlagKind::IssuePointMiddle);
            let base_part = match (base_kind, pleg.flag_at) {
                (Some(kind), Some(at)) if issue_middle && u.want_part.is_some() => {
                    Some(LegFlagPart { kind, at })
                }
                _ => base_part,
            };
            let same_flagging =
                base_marked == u.leg.marked_route && same_part(base_part, u.want_part);
            let same_bends = same_points(&pleg.bends, &u.leg.bends);
            let same_gaps = same_ranges(&pleg.gaps, &u.leg.gaps);
            if same_flagging && same_bends && same_gaps {
                continue;
            }
            shared(self)?;
            if u.want_part.is_some() && u.part.is_none() {
                let note = u.dropped_note(self.ev);
                self.plan.notes.push(note);
            }
            let id = u32::try_from(v.object(obj).id).unwrap_or(0);
            let full = leg_element(id, a, b, &u.leg, u.flagging, u.part)?;
            let mut m = Merge::object(v.text, v.object(obj));
            for name in ["id", "start-control", "end-control"] {
                m.attr(name, true, None);
            }
            let mut kids = Kids::of(full);
            let keep_flagging = same_flagging && u.want_part == u.part;
            m.kids(&["flagging"], keep_flagging, kids.take("flagging"));
            m.kids(&["bends"], same_bends, kids.take("bends"));
            m.kids(&["gaps"], same_gaps, kids.take("gaps"));
            let merged = m.finish(Store::Leg.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        let gone = |id: i64| {
            v.control_by_id
                .get(&id)
                .is_some_and(|bi| self.deleted_controls.contains(bi))
        };
        let dropped: Vec<usize> = v
            .leg_pairs
            .iter()
            .filter(|(_, (a, b))| gone(*a) || gone(*b))
            .map(|(obj, _)| *obj)
            .collect();
        for obj in dropped {
            self.edit(obj, Edit::Drop)?;
        }
        Ok(())
    }

    fn specials(&mut self) -> Result<(), PpenWriteError> {
        let v = self.v;
        let deleted_course_ids: HashSet<i64> = self
            .deleted_courses
            .iter()
            .map(|&bi| v.st.courses[bi].id)
            .collect();
        for si in 0..self.ev.specials.len() {
            let s = &self.ev.specials[si];
            let id = self.plan.ids.specials[si];
            let courses = &self.plan.special_courses[si];
            let Some(bi) = self.m.specials[si] else {
                let e = special_element(s, id, courses, (self.styles, si))?;
                self.insert(Store::Special, &e)?;
                continue;
            };
            let ps = &v.st.specials[bi];
            let Some(ri) = v.read_specials[bi] else {
                return Err(mismatch());
            };
            let (kind, ..) = geometry(s);
            let same_kind = ps.kind == kind;
            let (mine, theirs) = (geometry(s), geometry(&v.reader.specials[ri]));
            let same_points = same_kind && mine.1 == theirs.1;
            let (ev_parts, base_parts) = (
                parts(s, self.styles, si),
                parts(&v.reader.specials[ri], v.reader_styles, ri),
            );
            // A part differs when the object gives it and the file has another value or none. A kind change
            // rebuilds every part.
            let differs = |keys: &[&str]| {
                !same_kind
                    || ev_parts.iter().any(|(k, val)| {
                        keys.contains(k) && !base_parts.iter().any(|(bk, bv)| bk == k && bv == val)
                    })
            };
            // A text without a box gets a new one when its text, size or font change.
            let has_box = ev_parts.iter().any(|(k, _)| *k == "box");
            let box_changed = differs(&["box"]) || (!has_box && differs(&["text", "size", "font"]));
            let base_courses = (!ps.all).then(|| {
                ps.courses
                    .iter()
                    .copied()
                    .filter(|c| v.course_by_id.contains_key(c))
                    .collect::<Vec<_>>()
            });
            let same_courses = base_courses
                == courses
                    .as_ref()
                    .map(|c| c.iter().map(|&i| i64::from(i)).collect());
            let (d_text, d_font, d_look, d_image, d_attrs) = (
                differs(&["text"]),
                differs(&["size", "font"]),
                differs(&["appearance", "color", "columns", "radius"]),
                differs(&["format", "data"]),
                differs(&["orientation", "stretch"]),
            );
            if same_kind
                && same_points
                && same_courses
                && !(box_changed || d_text || d_font || d_look || d_image || d_attrs)
            {
                continue;
            }
            let obj = v.special_objs[bi];
            let mut m = Merge::object(v.text, v.object(obj));
            let full = special_element(s, id, courses, (self.styles, si))?;
            let mut kids = Kids::of(full.clone());
            m.attr("id", true, None);
            m.attr("kind", same_kind, attr_of(&full, "kind"));
            m.attr("orientation", !d_attrs, attr_of(&full, "orientation"));
            m.attr(
                "stretch",
                !d_attrs || attr_of(&full, "stretch").is_none(),
                attr_of(&full, "stretch"),
            );
            m.kids(&["text"], !d_text, kids.take("text"));
            m.kids(&["image-data"], !d_image, kids.take("image-data"));
            m.kids(&["font"], !d_font, kids.take("font"));
            m.kids(&["appearance"], !d_look, kids.take("appearance"));
            let same_locations = same_points && !box_changed;
            m.kids(&["location"], same_locations, kids.take("location"));
            m.kids(&["courses"], same_courses, vec![courses_element(courses)]);
            let merged = m.finish(Store::Special.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        // Kept special objects leave the course lists of deleted courses (`ChangeEvent.DeleteCourse`).
        for (bi, ps) in v.st.specials.iter().enumerate() {
            let obj = v.special_objs[bi];
            if self.deleted_specials.contains(&bi) {
                self.edit(obj, Edit::Drop)?;
                continue;
            }
            if self.matched_specials.contains(&bi)
                || ps.all
                || !ps.courses.iter().any(|c| deleted_course_ids.contains(c))
            {
                continue;
            }
            if ps.courses.iter().all(|c| deleted_course_ids.contains(c)) {
                self.deleted_specials.insert(bi);
                self.edit(obj, Edit::Drop)?;
                continue;
            }
            let mut m = Merge::object(v.text, v.object(obj));
            if let Some(i) = m.find_kid("courses") {
                let mut list = Merge::sub(v.text, &m.base_kids[i].0)?;
                for k in 0..list.base_kids.len() {
                    let (span, name) = &list.base_kids[k];
                    if *name == "course"
                        && sub_int(v.text, span, "course")
                            .is_some_and(|c| deleted_course_ids.contains(&c))
                    {
                        list.drop_kid(k);
                    }
                }
                if let Some(t) = list.finish("courses", 2, self.style) {
                    m.replace_kid(i, t);
                }
            }
            let merged = m.finish(Store::Special.element(), 1, self.style);
            self.replace(obj, merged)?;
        }
        Ok(())
    }

    /// The base objects the event does not mention and the patch does not delete.
    fn kept(&self) -> Vec<KeptObject> {
        let v = self.v;
        let id = |i: i64| u32::try_from(i).unwrap_or(0);
        let mut kept = Vec::new();
        for (bi, pc) in v.st.controls.iter().enumerate() {
            if !self.matched_controls.contains(&bi) && !self.deleted_controls.contains(&bi) {
                kept.push(KeptObject::Control {
                    id: id(pc.id),
                    code: v.reader.controls[bi].code.clone(),
                });
            }
        }
        for (bi, pc) in v.st.courses.iter().enumerate() {
            if !self.matched_courses.contains(&bi) && !self.deleted_courses.contains(&bi) {
                kept.push(KeptObject::Course {
                    id: id(pc.id),
                    name: pc.name.clone(),
                });
            }
        }
        for (bi, ps) in v.st.specials.iter().enumerate() {
            if !self.matched_specials.contains(&bi) && !self.deleted_specials.contains(&bi) {
                kept.push(KeptObject::Special {
                    id: id(v.object(v.special_objs[bi]).id),
                    kind: ps.kind.clone(),
                });
            }
        }
        kept
    }

    /// The base text with the edits applied and the new objects after the last base object of their store.
    fn assemble(self, kept: Vec<KeptObject>) -> Result<Written, PpenWriteError> {
        let v = self.v;
        let text = v.text;
        let mut last: BTreeMap<Store, usize> = BTreeMap::new();
        for o in &v.base.objects {
            last.insert(o.kind, o.span.end);
        }
        let stores = [
            Store::Control,
            Store::Course,
            Store::CourseControl,
            Store::Leg,
            Store::Special,
        ];
        let anchor = |s: Store| {
            stores
                .iter()
                .rev()
                .filter(|t| **t <= s)
                .find_map(|t| last.get(t).copied())
                .unwrap_or(v.base.event.end)
        };
        let mut splices: Vec<(usize, usize, String)> = Vec::new();
        for (obj, e) in self.edits {
            let span = &v.object(obj).span;
            let t = match e {
                Edit::Drop => String::new(),
                Edit::Replace(t) => t,
            };
            splices.push((span.start, span.end, t));
        }
        if let Some(t) = self.event_edit {
            splices.push((v.base.event.start, v.base.event.end, t));
        }
        let inserting = !self.inserts.is_empty();
        for (store, texts) in self.inserts {
            let at = anchor(store);
            for t in texts {
                splices.push((at, at, t));
            }
        }
        if inserting && v.base.event.is_empty() && text[..v.base.event.start].ends_with("/>") {
            return Err(PpenWriteError::Unsupported(
                "the base file has an empty root element; write the event from scratch".into(),
            ));
        }
        splices.sort_by_key(|(s, e, _)| (*s, *e));
        let mut out = String::with_capacity(text.len());
        let mut pos = 0;
        for (s, e, t) in splices {
            out.push_str(&text[pos..s]);
            out.push_str(&t);
            pos = e;
        }
        out.push_str(&text[pos..]);
        if out.len() > MAX_COURSE_FILE_BYTES {
            return Err(PpenWriteError::Limit(format!(
                "the file would be larger than {} MiB",
                MAX_COURSE_FILE_BYTES / (1024 * 1024)
            )));
        }
        Ok(Written {
            text: out,
            ids: self.plan.ids,
            kept,
            notes: self.plan.notes,
        })
    }
}
