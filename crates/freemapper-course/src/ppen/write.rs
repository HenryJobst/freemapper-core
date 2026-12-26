// SPDX-License-Identifier: AGPL-3.0-or-later

//! Writer for Purple Pen's native event files (`.ppen`), the inverse of [`read_ppen`](super::read_ppen).
//!
//! The output follows Purple Pen's own writer (`EventDB.Save` and the `WriteAttributesAndContent` methods in
//! `src/PurplePenCore/EventDB.cs` at the commit the reader names): .NET's `XmlTextWriter` with
//! `Formatting.Indented`. That means one element per line, two spaces of indent per level, attributes as
//! `name="value"` separated by one space, an empty element as `<x a="1" />`, an element with only text on one
//! line, and no XML declaration. Purple Pen 3.x on Windows writes a UTF-8 byte order mark and CRLF line ends.
//! Every number is written as an `f32` in its shortest round-trip form without an exponent, since Purple Pen
//! stores `float`.
//!
//! [`write_ppen`] writes an event from scratch. It takes the event in file frame (mm, y up) and never flips.
//! The stores come in `EventDB.Save`'s order (`event`, controls, courses, course-controls, legs, special
//! objects), each in event order. Purple Pen keeps one leg per ordered pair of controls and circle gaps per
//! control and scale, so two courses that draw them differently are refused. The event is checked against the
//! reader's limits before anything is built, and content the file cannot hold is refused instead of dropped.
//!
//! A patch of an existing file keeps every byte the writer does not change. The base parse (`base.rs`) splits
//! the file into its top-level objects and the bytes around them, takes the output style from the file, and
//! refuses a file from a Purple Pen version the writer does not know. Purple Pen writes no version number, so
//! the gate checks the shape of the file: root `course-scribe-event` without attributes, at most one
//! `event`, top-level children only `event`, `control`, `course`, `course-control`, `leg` and
//! `special-object`, UTF-8. Unknown content below the top level passes, because Purple Pen skips it on load
//! and the patch carries it.
//!
//! [`write_ppen_patch`] (`patch.rs`) writes an event into such a base file. It reads the base with the reader
//! too and compares every field it owns with the reader's value as `f32`. A field that did not change keeps
//! its bytes; a changed one comes from the same element builders as a file from scratch. The `<event>`
//! element stays as it is, and so does every object the event does not mention.

mod base;
mod extras;
mod out;
mod patch;

pub use patch::{
    Deletions, PatchOptions, write_ppen_patch, write_ppen_patch_full, write_ppen_patch_styled,
    write_ppen_patch_variations,
};

use std::collections::{BTreeMap, HashMap, HashSet};

use out::{Body, Child, Element, Style, num, text_ok, write_element};

use super::{DEFAULT_PRINT_SCALE, MAX_COURSE_CONTROLS, MAX_GAP_SCALES, ROOT, gap_key};
use crate::CourseError;
use crate::extras::{ControlExtras, EventExtras, PpenExtras, StopExtras};
use crate::model::*;
use crate::variation::{LegEnd, SplitKind, VariationCourse, make_leg};

/// Why an event could not be written as a `.ppen`.
#[derive(Debug, thiserror::Error)]
pub enum PpenWriteError {
    /// The base file of a patch is unreadable or over a reader limit.
    #[error(transparent)]
    Base(#[from] CourseError),
    #[error("the .ppen comes from a Purple Pen version this writer does not know: {0}")]
    UnknownVersion(String),
    #[error("cannot be written to a .ppen: {0}")]
    Unsupported(String),
    #[error("invalid event: {0}")]
    Invalid(String),
    #[error(
        "courses {first} and {second} draw the leg {from} to {to} differently; Purple Pen keeps one leg per pair of controls"
    )]
    SharedLeg {
        from: String,
        to: String,
        first: String,
        second: String,
    },
    #[error(
        "courses {first} and {second} give control {control} different circle gaps at 1:{scale}"
    )]
    SharedCircleGaps {
        control: String,
        scale: i64,
        first: String,
        second: String,
    },
    #[error("too large for a .ppen: {0}")]
    Limit(String),
}

/// The line end of a written file. Purple Pen on Windows writes CRLF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnding {
    #[default]
    Crlf,
    Lf,
}

impl LineEnding {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            LineEnding::Crlf => "\r\n",
            LineEnding::Lf => "\n",
        }
    }
}

/// What a file written from scratch states about the event beyond the courses: the map, the standards and the
/// language of the descriptions.
#[derive(Debug, Clone, PartialEq)]
pub struct ScratchOptions {
    pub map: PpenMap,
    pub map_standard: MapStandard,
    /// The standard of every control description; each `Description::standard` must equal it.
    pub description_standard: DescriptionStandard,
    /// The language of the description texts, such as "de" or "en".
    pub description_lang: String,
    pub line_ending: LineEnding,
}

/// The map file an event refers to (`event/map`), with its path as Purple Pen stores it.
#[derive(Debug, Clone, PartialEq)]
pub enum PpenMap {
    None,
    Ocad { path: String },
    Bitmap { path: String, dpi: f64 },
    Pdf { path: String },
}

/// The map standard (`standards/@map`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapStandard {
    Isom2000,
    Isom2017,
    Issprom2019,
}

impl MapStandard {
    /// The value Purple Pen writes.
    pub fn as_str(self) -> &'static str {
        match self {
            MapStandard::Isom2000 => "2000",
            MapStandard::Isom2017 => "2017",
            MapStandard::Issprom2019 => "Spr2019",
        }
    }
}

/// The control description standard (`standards/@description`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptionStandard {
    Iof2004,
    Iof2018,
}

impl DescriptionStandard {
    /// The value Purple Pen writes, which is also the reader's `Description::standard`.
    pub fn as_str(self) -> &'static str {
        match self {
            DescriptionStandard::Iof2004 => "2004",
            DescriptionStandard::Iof2018 => "2018",
        }
    }
}

/// A written `.ppen`.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The file, byte order mark included.
    pub text: String,
    /// The id each object of the event got.
    pub ids: AssignedIds,
    /// Objects of a patch's base file that the event did not mention and that were kept; empty from scratch.
    pub kept: Vec<KeptObject>,
    pub notes: Vec<WriteNote>,
}

/// The Purple Pen ids of the written objects, parallel to the event's `controls`, `courses` and `specials`
/// (and to the variation courses).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssignedIds {
    pub controls: Vec<u32>,
    pub courses: Vec<u32>,
    pub specials: Vec<u32>,
    /// The ids of the variation courses handed to [`write_ppen_variations`], parallel to them. Empty for
    /// the other functions.
    pub variation_courses: Vec<u32>,
}

/// An object of a patch's base file that the event did not mention, kept as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptObject {
    Control { id: u32, code: String },
    Course { id: u32, name: String },
    Special { id: u32, kind: String },
}

/// Something written differently from what the event says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteNote {
    /// The leg is not a marked route in the event, but Purple Pen flags it on its own: it leads into a map
    /// exchange or into a finish whose symbol is 14.1.
    FlaggingImplied {
        course: String,
        from: String,
        to: String,
    },
    /// The partial flagging of a leg (`Leg::flag_part`) was left out, because its point is not one of the leg's
    /// bends and Purple Pen refuses such a leg (for example after a patch moved the bends). `course` is the
    /// first event course on the leg.
    PartialFlaggingDropped {
        course: String,
        from: String,
        to: String,
    },
}

/// Purple Pen keeps ids as `int`, and 0 means "none".
const MAX_ID: u32 = i32::MAX as u32;

/// `options/@description-kind` of a course: Purple Pen's value for a new course (`DescriptionKind.Symbols`).
const DEFAULT_DESCRIPTION_KIND: &str = "symbols";

/// The symbols Purple Pen offers for the one description symbol of a finish, crossing point or map issue point
/// (`symbols.xml` at the reader's commit, kinds Z, X and V), the first being the one `AddControlMode` gives a
/// new control. After loading a file, Purple Pen looks this symbol up for every such control
/// (`DescriptionFormatter.GetDirectiveLine` in the All Controls view it opens first) and throws if it is
/// missing or unknown. `None` for the other kinds, which have six columns.
fn directive_symbols(kind: ControlKind, map_issue: bool) -> Option<&'static [&'static str]> {
    if map_issue {
        return Some(&["13.6"]);
    }
    match kind {
        ControlKind::Finish => Some(&["14.3", "14.1", "14.2"]),
        ControlKind::CrossingPoint => Some(&["13.3", "13.4"]),
        _ => None,
    }
}

/// Symbols whose texts have two placeholders, for the two features they combine (`symbols.xml`). Purple Pen's
/// `Textifier` formats the symbol of column C, and of column G unless it is `11.15`, with one argument, so
/// one of these there makes it throw.
const COMBINATION_SYMBOLS: &[&str] = &[
    "10.1",
    "10.1single",
    "10.2",
    "10.2single",
    "9.2",
    "9.3high",
    "9.3deep",
    "9.4",
    "11.15single",
    "basic_combo",
    "course_length_climb",
];

/// Writes `event` as a new `.ppen` file. Text and line special objects get Purple Pen's default look; see
/// [`write_ppen_styled`] for one of their own.
pub fn write_ppen(event: &RawEvent, options: &ScratchOptions) -> Result<Written, PpenWriteError> {
    write_ppen_styled(event, &SpecialStyles::default(), options)
}

/// Writes `event` as a new `.ppen` file, with the font, box and colour of its texts and the appearance of its
/// lines from `styles`. An object without an entry gets Purple Pen's default look: Arial, a box worked out
/// from the text and its size, the line of a new line.
pub fn write_ppen_styled(
    event: &RawEvent,
    styles: &SpecialStyles,
    options: &ScratchOptions,
) -> Result<Written, PpenWriteError> {
    write_ppen_full(event, styles, &PpenExtras::default(), options)
}

/// Writes `event` as a new `.ppen` file like [`write_ppen_styled`], with what the model leaves out from
/// `extras` (core ADR 0060): the event settings, and the punch patterns, texts and map issue points of the
/// controls and stops by their index in `event`.
///
/// A `None` field of [`EventExtras`] gives what the writer always wrote; `Some` makes the file say exactly
/// that. `description_standard` and `description_lang` replace the two fields of `options`, and
/// `appearance.scale_sizes` is the item scaling the circle gaps of the courses are keyed by. An entry of
/// `extras.controls` or `extras.stops` is the whole truth for its object. With empty extras the file is
/// the one `write_ppen_styled` writes, byte for byte.
pub fn write_ppen_full(
    event: &RawEvent,
    styles: &SpecialStyles,
    extras: &PpenExtras,
    options: &ScratchOptions,
) -> Result<Written, PpenWriteError> {
    write_ppen_variations(event, &[], styles, extras, options)
}

/// Writes `event` and its variation courses as a new `.ppen` file like [`write_ppen_full`]. A variation
/// course is a course with forks and loops (see [`crate::variation`]); it is not part of
/// `event.courses`, which holds the plain courses. Each is written with its graph: the course-controls with
/// `variation`, `variation-end` and the `<variation>` children, in the order of its nodes, with its legs and
/// the circle gaps of its stops.
///
/// - A variation course sits among the courses at its `index`: after that many plain courses (a larger
///   index goes last), several with one index in the order given. The `order` of the courses counts on from
///   1 in that sequence.
/// - Course ids are those of [`assign_ids`](Written::ids) for all courses together, the plain ones first,
///   and come back in [`AssignedIds::variation_courses`]. The course-controls of the variation courses are
///   numbered after those of the plain courses, node by node; `Node::cc` is not written (a file from scratch
///   has no ids to keep). Read back, the course equals the given one but for `id` and the `cc` of its nodes.
/// - The controls come from `event.controls`: each node's `Stop::control` names one, and every `control_id` of
///   the course names one control only. Legs and circle gaps share their rules with the plain courses
///   (a leg or the gaps of a control that two courses draw differently are refused). The `extras` of
///   stops (text lines) do not reach variation courses.
/// - The course data of the variation course (climb, length, title, load, hide, first control number, print
///   scale) is written as for a plain course.
///
/// Only a [`VariationCourse`] that [`from_graph`](VariationCourse::from_graph) or the reader made can be
/// handed in, so the graph is one the reader walks; nothing is written for a graph that was not accepted.
pub fn write_ppen_variations(
    event: &RawEvent,
    variations: &[VariationCourse],
    styles: &SpecialStyles,
    extras: &PpenExtras,
    options: &ScratchOptions,
) -> Result<Written, PpenWriteError> {
    let options = &effective_options(options, &extras.event)?;
    check_limits(event)?;
    check_variation_limits(event, variations)?;
    extras::check_extras(extras, event)?;
    let map_scale = event
        .source
        .map_scale
        .filter(|s| *s > 0)
        .ok_or_else(|| PpenWriteError::Invalid("the event has no map scale".into()))?;
    let mut course_ids = assign_ids(
        event
            .courses
            .iter()
            .map(|c| c.id)
            .chain(variations.iter().map(|v| v.id)),
        "course",
    )?;
    let variation_ids = course_ids.split_off(event.courses.len());
    let ids = AssignedIds {
        controls: assign_ids(event.controls.iter().map(|c| c.id), "control")?,
        courses: course_ids,
        specials: assign_ids(event.specials.iter().map(Special::id), "special object")?,
        variation_courses: variation_ids,
    };
    let issue: Vec<bool> = event
        .controls
        .iter()
        .enumerate()
        .map(|(i, c)| wants_map_issue(c, extras.controls.get(&i)))
        .collect();
    let plan = Plan::new(
        event,
        variations,
        Frame {
            ids,
            map_scale: Some(f64::from(map_scale)),
            item_scaling: extras
                .event
                .appearance
                .as_ref()
                .and_then(|a| a.scale_sizes)
                .unwrap_or(ItemScaling::None),
            map_issue: issue.clone(),
            kept_symbols: vec![None; event.controls.len()],
            other_courses: Vec::new(),
        },
    )?;
    let style = Style::purple_pen(options.line_ending);

    let mut children = vec![Child::Element(event_element(
        event,
        options,
        map_scale,
        &extras.event,
    )?)];
    for (i, c) in event.controls.iter().enumerate() {
        children.push(Child::Element(control_element(
            c,
            plan.ids.controls[i],
            &plan.circle_gaps[i],
            options.description_standard.as_str(),
            issue[i],
            extras.controls.get(&i),
        )?));
    }
    let sequence = course_sequence(event.courses.len(), variations);
    for (pos, entry) in sequence.iter().enumerate() {
        match *entry {
            Entry::Course(i) => {
                let first = plan.cc_ids[i].first().copied();
                children.push(Child::Element(course_element(
                    &event.courses[i],
                    plan.ids.courses[i],
                    pos + 1,
                    first,
                )?));
            }
            Entry::Variation(i) => {
                let first = plan.var_cc_ids[i].first().copied();
                children.push(Child::Element(course_element(
                    &course_data(&variations[i]),
                    plan.ids.variation_courses[i],
                    pos + 1,
                    first,
                )?));
            }
        }
    }
    for (ci, course) in event.courses.iter().enumerate() {
        let ids = &plan.cc_ids[ci];
        for (si, stop) in course.stops.iter().enumerate() {
            let control = plan.stop_controls[ci][si];
            children.push(Child::Element(course_control_element(
                ids[si],
                plan.ids.controls[control],
                stop,
                exchange(stop, &event.controls[control]),
                ids.get(si + 1).copied(),
                extras.stops.get(&(ci, si)),
            )?));
        }
    }
    for (vi, v) in variations.iter().enumerate() {
        for (ni, node) in v.nodes().iter().enumerate() {
            let control = plan.var_controls[vi][ni];
            let ids = &plan.var_cc_ids[vi];
            let split = node.split.map(|si| {
                let s = &v.splits()[si];
                SplitOut {
                    kind: s.kind,
                    end: ids[s.end],
                    members: s.members.iter().map(|&m| ids[m]).collect(),
                }
            });
            children.push(Child::Element(course_control_element_split(
                ids[ni],
                plan.ids.controls[control],
                &node.stop,
                exchange(&node.stop, &event.controls[control]),
                node.next.map(|n| ids[n]),
                None,
                split.as_ref(),
            )?));
        }
    }
    let mut next_leg = 0;
    let mut dropped = Vec::new();
    for leg in &plan.legs {
        if leg.part.is_none() && leg.want_part.is_some() {
            dropped.push(leg.dropped_note(event));
        }
        if !leg.written() {
            continue;
        }
        next_leg += 1;
        children.push(Child::Element(leg_element(
            next_leg,
            plan.ids.controls[leg.from],
            plan.ids.controls[leg.to],
            &leg.leg,
            leg.flagging,
            leg.part,
        )?));
    }
    for (i, s) in event.specials.iter().enumerate() {
        children.push(Child::Element(special_element(
            s,
            plan.ids.specials[i],
            &plan.special_courses[i],
            (styles, i),
        )?));
    }

    let root = Element {
        name: ROOT,
        attrs: Vec::new(),
        body: Body::Children(children),
    };
    let mut text = String::new();
    if style.bom {
        text.push('\u{FEFF}');
    }
    write_element(&mut text, &root, 0, &style);
    // XmlTextWriter ends the file with the root's end tag.
    let newline = style.newline.as_str();
    if text.ends_with(newline) {
        text.truncate(text.len() - newline.len());
    }
    if text.len() > MAX_COURSE_FILE_BYTES {
        return Err(PpenWriteError::Limit(format!(
            "the file would be larger than {} MiB",
            MAX_COURSE_FILE_BYTES / (1024 * 1024)
        )));
    }
    Ok(Written {
        text,
        ids: plan.ids,
        kept: Vec::new(),
        notes: plan.notes.into_iter().chain(dropped).collect(),
    })
}

/// The reader's limits, checked on the event before any work, so that the writer never builds a file its
/// own reader refuses. Points and text are counted as the reader counts them, once per course.
fn check_limits(ev: &RawEvent) -> Result<(), PpenWriteError> {
    let limit = |m: String| Err(PpenWriteError::Limit(m));
    if ev.controls.len() > MAX_CONTROLS {
        return limit(format!("more than {MAX_CONTROLS} controls"));
    }
    if ev.courses.len() > MAX_COURSES {
        return limit(format!("more than {MAX_COURSES} courses"));
    }
    if ev.specials.len() > MAX_SPECIALS {
        return limit(format!("more than {MAX_SPECIALS} special objects"));
    }
    let path = |n: usize| {
        if n > MAX_POINTS_PER_PATH {
            limit(format!(
                "more than {MAX_POINTS_PER_PATH} points in one path"
            ))
        } else {
            Ok(())
        }
    };
    let code = |c: &str| {
        if c.chars().count() > MAX_CODE_LEN {
            limit(format!(
                "control code longer than {MAX_CODE_LEN} characters"
            ))
        } else {
            Ok(())
        }
    };
    let name = |n: &str, what: &str| {
        if n.chars().count() > MAX_NAME_LEN {
            limit(format!("{what} longer than {MAX_NAME_LEN} characters"))
        } else {
            Ok(())
        }
    };
    let mut points = 0usize;
    let mut text = 0usize;
    for c in &ev.controls {
        code(&c.code)?;
        text = text.saturating_add(c.code.len());
        if let Some(d) = &c.description {
            text = text.saturating_add(d.standard.len());
        }
    }
    for c in &ev.courses {
        name(&c.name, "course name")?;
        text = text.saturating_add(c.name.len());
        if let Some(t) = &c.secondary_title {
            name(t, "secondary title")?;
            text = text.saturating_add(t.len());
        }
        if c.stops.len() > MAX_STOPS_PER_COURSE {
            return limit(format!(
                "more than {MAX_STOPS_PER_COURSE} stops in a course"
            ));
        }
        for s in &c.stops {
            code(&s.control)?;
            text = text.saturating_add(s.control.len());
            path(s.circle_gaps.len())?;
            points = points.saturating_add(s.circle_gaps.len());
        }
        for l in &c.legs {
            path(l.bends.len())?;
            path(l.gaps.len())?;
            points = points.saturating_add(l.bends.len() + l.gaps.len());
        }
    }
    for s in &ev.specials {
        let n = special_points(s);
        path(n)?;
        points = points.saturating_add(n);
        match s {
            Special::Image { data_base64: t, .. } | Special::Text { text: t, .. } => {
                text = text.saturating_add(t.len());
            }
            _ => {}
        }
        if let CourseFilter::Only(names) = s.courses() {
            if names.len() > MAX_COURSES {
                return limit(format!(
                    "more than {MAX_COURSES} courses for one special object"
                ));
            }
            for n in names {
                text = text.saturating_add(n.len());
            }
        }
    }
    if points > MAX_TOTAL_POINTS {
        return limit(format!(
            "more than {MAX_TOTAL_POINTS} points, gaps and special points in all courses together"
        ));
    }
    if text > MAX_TOTAL_TEXT_BYTES {
        return limit(format!(
            "more than {} MiB of codes, names and description standards",
            MAX_TOTAL_TEXT_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}

/// The courses of an event with variation courses, in file order.
#[derive(Debug, Clone, Copy)]
enum Entry {
    Course(usize),
    Variation(usize),
}

/// A variation course goes after as many plain courses as its `index` says, a larger index last.
fn course_sequence(plain: usize, variations: &[VariationCourse]) -> Vec<Entry> {
    let mut out = Vec::with_capacity(plain + variations.len());
    let place = |out: &mut Vec<Entry>, at: usize| {
        for (vi, v) in variations.iter().enumerate() {
            if v.index.min(plain) == at {
                out.push(Entry::Variation(vi));
            }
        }
    };
    for ci in 0..plain {
        place(&mut out, ci);
        out.push(Entry::Course(ci));
    }
    place(&mut out, plain);
    out
}

/// The course data of a variation course as a [`Course`] without stops, for the `<course>` element.
fn course_data(v: &VariationCourse) -> Course<RawPoint> {
    Course {
        id: v.id,
        name: v.name.clone(),
        family: None,
        kind: v.kind,
        legs: Vec::new(),
        stops: Vec::new(),
        climb_m: v.climb_m,
        length_m: v.length_m,
        print_scale_hint: v.print_scale_hint,
        course_obj_ratio: v.course_obj_ratio,
        secondary_title: v.secondary_title.clone(),
        load: v.load,
        hide_from_reports: v.hide_from_reports,
        first_control_number: v.first_control_number,
        score_column: v.score_column,
        part: None,
    }
}

/// The reader's limits for the variation courses, on top of those of the event.
fn check_variation_limits(
    ev: &RawEvent,
    variations: &[VariationCourse],
) -> Result<(), PpenWriteError> {
    if ev.courses.len() + variations.len() > MAX_COURSES {
        return Err(PpenWriteError::Limit(format!(
            "more than {MAX_COURSES} courses"
        )));
    }
    let mut points = 0usize;
    for v in variations {
        if v.name.chars().count() > MAX_NAME_LEN {
            return Err(PpenWriteError::Limit(format!(
                "course name longer than {MAX_NAME_LEN} characters"
            )));
        }
        if v.nodes().len() > MAX_COURSE_CONTROLS {
            return Err(PpenWriteError::Limit(format!(
                "more than {MAX_COURSE_CONTROLS} course controls"
            )));
        }
        for n in v.nodes() {
            if n.stop.control.chars().count() > MAX_CODE_LEN
                || n.stop.circle_gaps.len() > MAX_POINTS_PER_PATH
            {
                return Err(PpenWriteError::Limit(
                    "a stop of a variation course is too large".into(),
                ));
            }
            points = points.saturating_add(n.stop.circle_gaps.len());
        }
        for (_, l) in v.legs() {
            points = points.saturating_add(l.bends.len() + l.gaps.len());
        }
    }
    if points > MAX_TOTAL_POINTS {
        return Err(PpenWriteError::Limit(format!(
            "more than {MAX_TOTAL_POINTS} points, gaps and special points in all courses together"
        )));
    }
    Ok(())
}

/// The points of a special object, all rings together.
fn special_points(s: &Special<RawPoint>) -> usize {
    match s {
        Special::OutOfBounds { rings, .. }
        | Special::Dangerous { rings, .. }
        | Special::TemporaryConstruction { rings, .. }
        | Special::WhiteOut { rings, .. } => rings.iter().map(Vec::len).sum(),
        Special::ForbiddenRoute { path, .. }
        | Special::Boundary { path, .. }
        | Special::MarkedRoute { path, .. }
        | Special::Line { path, .. } => path.len(),
        Special::FirstAid { .. }
        | Special::Water { .. }
        | Special::Text { .. }
        | Special::RegistrationMark { .. }
        | Special::OptionalCrossing { .. } => 1,
        Special::Image { .. }
        | Special::Descriptions { .. }
        | Special::Rectangle { .. }
        | Special::Ellipse { .. } => 2,
    }
}

/// One use of a leg: the ordered pair of controls (indices into the event's controls) and what is drawn.
struct LegUse<'a> {
    from: usize,
    to: usize,
    leg: std::borrow::Cow<'a, Leg<RawPoint>>,
    /// Purple Pen flags the leg on its own (`QueryEvent.GetLegFlagging`).
    implied: bool,
    /// The leg starts at a map issue point.
    from_issue: bool,
    /// `flagging kind="all"` is written: a marked route that Purple Pen does not flag on its own.
    flagging: bool,
    /// The partial flagging of a leg that is no marked route, as the model has it.
    want_part: Option<LegFlagPart<RawPoint>>,
    /// `want_part`, when its point is a bend of the leg; Purple Pen refuses a leg whose flagging point is not
    /// one (`Leg.Validate`), so the flagging is left out otherwise.
    part: Option<LegFlagPart<RawPoint>>,
    course: &'a str,
}

impl LegUse<'_> {
    /// The note for a flag part that is left out because its point is not a bend.
    fn dropped_note(&self, ev: &RawEvent) -> WriteNote {
        WriteNote::PartialFlaggingDropped {
            course: self.course.to_string(),
            from: ev.controls[self.from].code.clone(),
            to: ev.controls[self.to].code.clone(),
        }
    }

    /// A leg is written when there is something to write.
    fn written(&self) -> bool {
        !self.leg.bends.is_empty()
            || !self.leg.gaps.is_empty()
            || self.flagging
            || self.part.is_some()
    }

    /// Both uses give the same leg element.
    fn same(&self, other: &LegUse<'_>) -> bool {
        self.flagging == other.flagging
            && same_part(self.part, other.part)
            && same_points(&self.leg.bends, &other.leg.bends)
            && same_ranges(&self.leg.gaps, &other.leg.gaps)
    }
}

/// Both flag parts are the same, by the `f32` values that the file holds.
pub(crate) fn same_part(
    a: Option<LegFlagPart<RawPoint>>,
    b: Option<LegFlagPart<RawPoint>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.kind == b.kind
                && a.at.x_mm as f32 == b.at.x_mm as f32
                && a.at.y_mm as f32 == b.at.y_mm as f32
        }
        _ => false,
    }
}

static NO_LEG: Leg<RawPoint> = Leg {
    bends: Vec::new(),
    gaps: Vec::new(),
    marked_route: false,
    flag_part: None,
};

fn same_points(a: &[RawPoint], b: &[RawPoint]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| p.x_mm as f32 == q.x_mm as f32 && p.y_mm as f32 == q.y_mm as f32)
}

fn same_ranges(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| p.0 as f32 == q.0 as f32 && p.1 as f32 == q.1 as f32)
}

/// The circle gaps of one control by circle-gap scale, with the name of the course that set them first.
type ControlGaps<'a> = BTreeMap<i64, (&'a [(f64, f64)], &'a str)>;

/// What the plan of an event needs beyond the event: the ids of its objects and what the file around it
/// says. From scratch that is the event alone; a patch takes it from the base file.
struct Frame<'a> {
    ids: AssignedIds,
    /// The map scale and item scaling the circle gaps are keyed by.
    map_scale: Option<f64>,
    item_scaling: ItemScaling,
    /// Per control of the event: it is a map issue point in the file (the model reads those as starts).
    map_issue: Vec<bool>,
    /// Per control of the event: the symbol a finish, crossing point or map issue point keeps from the base
    /// file because the event gives none.
    kept_symbols: Vec<Option<&'a str>>,
    /// Courses of the file that are not in the event, by name and id, for the course lists of specials.
    other_courses: Vec<(&'a str, u32)>,
}

/// Everything about the event that the elements need and that takes more than one object to decide: ids,
/// the circle gaps per control and scale, the legs, and the course ids of the special objects.
struct Plan<'a> {
    ids: AssignedIds,
    /// Per course, the ids of its course-controls in stop order.
    cc_ids: Vec<Vec<u32>>,
    /// Per course and stop, the index of the control.
    stop_controls: Vec<Vec<usize>>,
    /// Per variation course, the ids of its course-controls by node, numbered after those of the other
    /// courses.
    var_cc_ids: Vec<Vec<u32>>,
    /// Per variation course and node, the index of the control.
    var_controls: Vec<Vec<usize>>,
    /// Per control, its circle gaps by scale and the course that set them first.
    circle_gaps: Vec<ControlGaps<'a>>,
    /// Every use of a pair of controls once, in first-use order.
    legs: Vec<LegUse<'a>>,
    special_courses: Vec<Option<Vec<u32>>>,
    notes: Vec<WriteNote>,
}

impl<'a> Plan<'a> {
    fn new(
        ev: &'a RawEvent,
        variations: &'a [VariationCourse],
        frame: Frame<'a>,
    ) -> Result<Plan<'a>, PpenWriteError> {
        let Frame {
            ids,
            map_scale,
            item_scaling,
            map_issue,
            kept_symbols,
            other_courses,
        } = frame;
        let mut by_code: HashMap<&str, usize> = HashMap::with_capacity(ev.controls.len());
        for (i, c) in ev.controls.iter().enumerate() {
            if by_code.insert(c.code.as_str(), i).is_some() {
                return Err(PpenWriteError::Invalid(format!(
                    "control code {} is used twice",
                    c.code
                )));
            }
        }

        let mut plan = Plan {
            ids,
            cc_ids: Vec::with_capacity(ev.courses.len()),
            stop_controls: Vec::with_capacity(ev.courses.len()),
            var_cc_ids: Vec::new(),
            var_controls: Vec::new(),
            circle_gaps: vec![BTreeMap::new(); ev.controls.len()],
            legs: Vec::new(),
            special_courses: Vec::with_capacity(ev.specials.len()),
            notes: Vec::new(),
        };
        let mut leg_index: HashMap<(usize, usize), usize> = HashMap::new();
        let mut next_cc = 0u32;
        for course in &ev.courses {
            if course.family.is_some() {
                return Err(PpenWriteError::Unsupported(format!(
                    "course {} belongs to a course family; Purple Pen has course families only as variations",
                    course.name
                )));
            }
            if course.legs.len() > course.stops.len().saturating_sub(1) {
                return Err(PpenWriteError::Invalid(format!(
                    "course {} has more legs than stops allow",
                    course.name
                )));
            }
            let key = gap_key(
                item_scaling,
                map_scale,
                course.print_scale_hint.map(f64::from),
            );
            let mut controls = Vec::with_capacity(course.stops.len());
            for stop in &course.stops {
                let &ci = by_code.get(stop.control.as_str()).ok_or_else(|| {
                    PpenWriteError::Invalid(format!(
                        "course {} visits control {}, which the event does not have",
                        course.name, stop.control
                    ))
                })?;
                check_stop(&course.name, stop, &ev.controls[ci])?;
                plan.add_gaps(ci, stop, key, &course.name)?;
                controls.push(ci);
            }
            for (i, w) in controls.windows(2).enumerate() {
                let leg = course.legs.get(i).unwrap_or(&NO_LEG);
                plan.add_leg(
                    ev,
                    (w[0], w[1]),
                    std::borrow::Cow::Borrowed(leg),
                    &course.name,
                    (&map_issue, &kept_symbols),
                    &mut leg_index,
                )?;
            }
            let mut ccs = Vec::with_capacity(course.stops.len());
            for _ in &course.stops {
                next_cc += 1;
                ccs.push(next_cc);
            }
            plan.cc_ids.push(ccs);
            plan.stop_controls.push(controls);
        }

        for v in variations {
            let key = gap_key(item_scaling, map_scale, v.print_scale_hint.map(f64::from));
            // A control id of the file names one control of the event.
            let mut by_id: HashMap<i64, usize> = HashMap::new();
            let mut controls = Vec::with_capacity(v.nodes().len());
            for node in v.nodes() {
                let &ci = by_code.get(node.stop.control.as_str()).ok_or_else(|| {
                    PpenWriteError::Invalid(format!(
                        "course {} visits control {}, which the event does not have",
                        v.name, node.stop.control
                    ))
                })?;
                if *by_id.entry(node.control_id).or_insert(ci) != ci {
                    return Err(PpenWriteError::Invalid(format!(
                        "course {} gives control id {} to two controls",
                        v.name, node.control_id
                    )));
                }
                check_stop(&v.name, &node.stop, &ev.controls[ci])?;
                plan.add_gaps(ci, &node.stop, key, &v.name)?;
                controls.push(ci);
            }
            // The legs the course can run: from a node to the next one, and to every member of the group
            // the next one belongs to.
            let mut pairs: Vec<((usize, usize), (i64, i64))> = Vec::new();
            for node in v.nodes() {
                let Some(next) = node.next else { continue };
                let targets = match v.nodes()[next].split {
                    Some(si) => v.splits()[si].members.clone(),
                    None => vec![next],
                };
                for t in targets {
                    let ids = (node.control_id, v.nodes()[t].control_id);
                    let at = (by_id[&ids.0], by_id[&ids.1]);
                    if !pairs.iter().any(|(p, _)| *p == at) {
                        pairs.push((at, ids));
                    }
                }
            }
            // The legs the file gave data for count too, between any two controls of the course.
            let mut keys: Vec<(i64, i64)> = v.legs().map(|(k, _)| k).collect();
            keys.sort_unstable();
            for (ida, idb) in keys {
                if let (Some(&a), Some(&b)) = (by_id.get(&ida), by_id.get(&idb))
                    && !pairs.iter().any(|(p, _)| *p == (a, b))
                {
                    pairs.push(((a, b), (ida, idb)));
                }
            }
            for ((a, b), (ida, idb)) in pairs {
                let spec = v.leg(ida, idb);
                let target = &ev.controls[b];
                let symbol = target
                    .description
                    .as_ref()
                    .and_then(|d| d.columns[0].as_deref())
                    .or(kept_symbols[b]);
                let end = |ci: usize, to: bool| LegEnd {
                    map_issue: !to && map_issue[ci],
                    map_exchange: to && ev.controls[ci].kind == ControlKind::MapExchange,
                    finish_14_1: to
                        && ev.controls[ci].kind == ControlKind::Finish
                        && symbol == Some("14.1"),
                };
                let (leg, _) = make_leg(end(a, false), end(b, true), spec);
                plan.add_leg(
                    ev,
                    (a, b),
                    std::borrow::Cow::Owned(leg),
                    &v.name,
                    (&map_issue, &kept_symbols),
                    &mut leg_index,
                )?;
            }
            let mut ccs = Vec::with_capacity(v.nodes().len());
            for _ in v.nodes() {
                next_cc += 1;
                ccs.push(next_cc);
            }
            plan.var_cc_ids.push(ccs);
            plan.var_controls.push(controls);
        }

        // Course names to ids; a name of two courses is ambiguous.
        let mut by_name: HashMap<&str, Option<u32>> =
            HashMap::with_capacity(ev.courses.len() + variations.len());
        let named = ev
            .courses
            .iter()
            .map(|c| c.name.as_str())
            .zip(plan.ids.courses.iter().copied())
            .chain(
                variations
                    .iter()
                    .map(|v| v.name.as_str())
                    .zip(plan.ids.variation_courses.iter().copied()),
            )
            .chain(other_courses);
        for (name, id) in named {
            by_name
                .entry(name)
                .and_modify(|v| *v = None)
                .or_insert(Some(id));
        }
        for s in &ev.specials {
            let list = match s.courses() {
                CourseFilter::All => None,
                CourseFilter::Only(names) => Some(
                    names
                        .iter()
                        .map(|n| match by_name.get(n.as_str()) {
                            Some(Some(id)) => Ok(*id),
                            Some(None) => Err(PpenWriteError::Invalid(format!(
                                "a special object names course {n}, and two courses have that name"
                            ))),
                            None => Err(PpenWriteError::Invalid(format!(
                                "a special object names course {n}, which the event does not have"
                            ))),
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            };
            plan.special_courses.push(list);
        }
        Ok(plan)
    }

    /// Records the circle gaps `stop` has at control `ci` under `key`; two courses must agree.
    fn add_gaps(
        &mut self,
        ci: usize,
        stop: &'a Stop,
        key: i64,
        course: &'a str,
    ) -> Result<(), PpenWriteError> {
        match self.circle_gaps[ci].get(&key) {
            Some((gaps, first)) if !same_ranges(gaps, &stop.circle_gaps) => {
                return Err(PpenWriteError::SharedCircleGaps {
                    control: stop.control.clone(),
                    scale: key,
                    first: first.to_string(),
                    second: course.to_string(),
                });
            }
            Some(_) => {}
            None => {
                let written = self.circle_gaps[ci].values().filter(|(g, _)| !g.is_empty());
                if !stop.circle_gaps.is_empty() && written.count() >= MAX_GAP_SCALES {
                    return Err(PpenWriteError::Limit(format!(
                        "circle gaps for more than {MAX_GAP_SCALES} scales at control {}",
                        stop.control
                    )));
                }
                self.circle_gaps[ci].insert(key, (&stop.circle_gaps, course));
            }
        }
        Ok(())
    }

    /// Records the use of the leg from control `from` to control `to` (indices into the event's controls) in
    /// `course`; a pair that another course drew differently is refused.
    fn add_leg(
        &mut self,
        ev: &'a RawEvent,
        (from, to): (usize, usize),
        leg: std::borrow::Cow<'a, Leg<RawPoint>>,
        course: &'a str,
        (map_issue, kept_symbols): (&[bool], &[Option<&str>]),
        leg_index: &mut HashMap<(usize, usize), usize>,
    ) -> Result<(), PpenWriteError> {
        let target = &ev.controls[to];
        let symbol = target
            .description
            .as_ref()
            .and_then(|d| d.columns[0].as_deref())
            .or(kept_symbols[to]);
        // Purple Pen flags these legs on its own (`QueryEvent.GetLegFlagging`).
        let implied = map_issue[from]
            || target.kind == ControlKind::MapExchange
            || (target.kind == ControlKind::Finish && symbol == Some("14.1"));
        if implied && !leg.marked_route {
            self.notes.push(WriteNote::FlaggingImplied {
                course: course.to_string(),
                from: ev.controls[from].code.clone(),
                to: target.code.clone(),
            });
        }
        // A partial flagging goes with a leg that is no marked route, and Purple Pen refuses one whose
        // point is not a bend of the leg (`Leg.Validate`). The marked route from a map issue point keeps the
        // place of the point.
        let part = leg.flag_part.filter(|p| {
            !(leg.marked_route || implied)
                || (map_issue[from] && p.kind == LegFlagKind::IssuePointMiddle)
        });
        let kept = part.filter(|p| {
            leg.bends
                .iter()
                .any(|b| b.x_mm as f32 == p.at.x_mm as f32 && b.y_mm as f32 == p.at.y_mm as f32)
        });
        let use_ = LegUse {
            from,
            to,
            flagging: leg.marked_route && !implied,
            leg,
            implied,
            from_issue: map_issue[from],
            want_part: part,
            part: kept,
            course,
        };
        match leg_index.get(&(from, to)) {
            Some(&li) => {
                let first = &self.legs[li];
                if !first.same(&use_) {
                    return Err(PpenWriteError::SharedLeg {
                        from: ev.controls[from].code.clone(),
                        to: target.code.clone(),
                        first: first.course.to_string(),
                        second: course.to_string(),
                    });
                }
            }
            None => {
                leg_index.insert((from, to), self.legs.len());
                self.legs.push(use_);
            }
        }
        Ok(())
    }
}

/// An object keeps its id when it has one that is valid and unique in its store; any other gets the largest
/// id of the store plus one, counting up in event order.
fn assign_ids(
    given: impl Iterator<Item = Option<u32>> + Clone,
    what: &str,
) -> Result<Vec<u32>, PpenWriteError> {
    let valid = |id: Option<u32>| id.filter(|i| (1..=MAX_ID).contains(i));
    let mut next = given.clone().filter_map(valid).max().unwrap_or(0);
    let mut used = HashSet::new();
    given
        .map(|id| match valid(id) {
            Some(i) if used.insert(i) => Ok(i),
            _ => {
                if next >= MAX_ID {
                    return Err(PpenWriteError::Limit(format!(
                        "no {what} id left below {MAX_ID}"
                    )));
                }
                next += 1;
                used.insert(next);
                Ok(next)
            }
        })
        .collect()
}

/// Refuses what a course-control cannot hold.
fn check_stop(
    course: &str,
    stop: &Stop,
    control: &Control<RawPoint>,
) -> Result<(), PpenWriteError> {
    let at = || format!("course {course}, control {}", stop.control);
    if stop.number.is_some() {
        return Err(PpenWriteError::Unsupported(format!(
            "{}: a number placement; convert it with offset_from_placement first",
            at()
        )));
    }
    match stop.kind {
        None => {}
        Some(k) if k == control.kind => {}
        Some(ControlKind::MapExchange) if control.kind == ControlKind::Control => {}
        Some(k) => {
            return Err(PpenWriteError::Unsupported(format!(
                "{}: the stop is a {k:?} only in this course; Purple Pen allows that only for a map exchange \
                 at a normal control",
                at()
            )));
        }
    }
    if stop.map_flip && !exchange(stop, control) {
        return Err(PpenWriteError::Unsupported(format!(
            "{}: a map flip without a map exchange",
            at()
        )));
    }
    Ok(())
}

/// The stop is a map exchange, so its course-control carries `map-exchange="true"`: at a map-exchange
/// control, or as a map exchange at a normal control. Purple Pen counts the parts of a course from this flag
/// alone (`QueryEvent.CountCourseParts`), and `CourseControl.Validate` requires it at a map-exchange control.
fn exchange(stop: &Stop, control: &Control<RawPoint>) -> bool {
    control.kind == ControlKind::MapExchange
        || (stop.kind == Some(ControlKind::MapExchange) && control.kind == ControlKind::Control)
}

fn el(name: &'static str, attrs: Vec<(&'static str, String)>, body: Body) -> Element {
    Element {
        name,
        attrs: attrs.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        body,
    }
}

fn text_el(name: &'static str, text: &str, what: &str) -> Result<Element, PpenWriteError> {
    text_ok(text, what)?;
    Ok(el(name, Vec::new(), Body::Text(text.to_string())))
}

fn point_el(name: &'static str, p: &RawPoint, what: &str) -> Result<Element, PpenWriteError> {
    Ok(el(
        name,
        vec![
            ("x", num(p.x_mm, &format!("{what} x"))?),
            ("y", num(p.y_mm, &format!("{what} y"))?),
        ],
        Body::Empty,
    ))
}

fn children(elements: Vec<Element>) -> Body {
    Body::Children(elements.into_iter().map(Child::Element).collect())
}

/// The options with the standard and the language that the event extras name instead.
fn effective_options(
    options: &ScratchOptions,
    e: &EventExtras,
) -> Result<ScratchOptions, PpenWriteError> {
    extras::check_event_extras(e)?;
    let mut o = options.clone();
    match e.description_standard.as_deref() {
        Some("2004") => o.description_standard = DescriptionStandard::Iof2004,
        Some("2018") => o.description_standard = DescriptionStandard::Iof2018,
        _ => {}
    }
    if let Some(l) = &e.description_lang {
        o.description_lang.clone_from(l);
    }
    Ok(o)
}

/// `<event id="1">`: title, map, standards, all-controls, the punch card, course-appearance, descriptions, and
/// the colour of the overprint in OCAD and the custom symbol texts, as `extras` give them.
fn event_element(
    ev: &RawEvent,
    options: &ScratchOptions,
    map_scale: u32,
    extras: &EventExtras,
) -> Result<Element, PpenWriteError> {
    let mut kids = Vec::new();
    if let Some(t) = &ev.source.event_name {
        kids.push(text_el("title", t, "event title")?);
    }
    let scale = map_scale.to_string();
    let mut attrs = vec![("kind", String::new()), ("scale", scale.clone())];
    let (kind, path) = match &options.map {
        PpenMap::None => ("none", None),
        PpenMap::Ocad { path } => {
            attrs.push(("ignore-missing-fonts", "false".into()));
            ("OCAD", Some(path))
        }
        PpenMap::Bitmap { path, dpi } => {
            attrs.push(("dpi", num(*dpi, "map dpi")?));
            ("bitmap", Some(path))
        }
        PpenMap::Pdf { path } => ("PDF", Some(path)),
    };
    attrs[0].1 = kind.into();
    let body = match path {
        Some(p) => {
            text_ok(p, "map path")?;
            Body::Text(p.clone())
        }
        None => Body::Empty,
    };
    if path.is_some_and(|p| p.is_empty()) {
        return Err(PpenWriteError::Invalid(
            "the map path is empty; Purple Pen would look for the map in a directory".into(),
        ));
    }
    kids.push(el("map", attrs, body));
    kids.push(el(
        "standards",
        vec![
            ("map", options.map_standard.as_str().into()),
            ("description", options.description_standard.as_str().into()),
        ],
        Body::Empty,
    ));
    kids.push(el(
        "all-controls",
        vec![
            ("print-scale", scale),
            ("description-kind", "symbols".into()),
        ],
        Body::Empty,
    ));
    if let Some(c) = &extras.punch_card {
        kids.push(el("punch-card", extras::punch_card_attrs(c), Body::Empty));
    }
    let appearance = extras.appearance.as_ref();
    let course_look = match appearance {
        Some(a) => extras::appearance_attrs(a)?.0,
        None => Vec::new(),
    };
    kids.push(el("course-appearance", course_look, Body::Empty));
    // Purple Pen reads an empty `lang` as a missing one and refuses the file.
    kids.push(el(
        "descriptions",
        extras::descriptions_attrs(
            Some(&options.description_lang),
            appearance.and_then(|a| a.descriptions_purple),
        )?,
        Body::Empty,
    ));
    if let Some(overprint) = appearance.and_then(|a| a.ocad_overprint) {
        kids.push(el(
            "ocad",
            vec![("overprint-colors", overprint.to_string())],
            Body::Empty,
        ));
    }
    for s in extras.symbol_texts.iter().flatten() {
        kids.push(extras::symbol_element(s)?);
    }
    Ok(el("event", vec![("id", "1".into())], children(kids)))
}

/// The extras make the control `c` a map issue point: a start with a place for it.
pub(super) fn wants_map_issue(c: &Control<RawPoint>, x: Option<&ControlExtras>) -> bool {
    c.kind == ControlKind::Start && x.is_some_and(|x| x.map_issue.is_some())
}

/// `<control>`: id, kind and (crossing points only) orientation; code (normal controls only), location,
/// descriptions and the circle gaps per scale (`CircleGap.EncodeGaps`). `map_issue` says that the control is a
/// map issue point in the file (the model reads it as a start), which holds one description symbol.
fn control_element(
    c: &Control<RawPoint>,
    id: u32,
    gaps: &ControlGaps<'_>,
    standard: &str,
    map_issue: bool,
    extra: Option<&ControlExtras>,
) -> Result<Element, PpenWriteError> {
    let what = format!("control {}", c.code);
    let (punch, after) = match extra {
        Some(x) => extras::control_extra_elements(x, &what)?,
        None => (None, Vec::new()),
    };
    let kind = match c.kind {
        ControlKind::Start if map_issue => "map-issue",
        ControlKind::Start => "start",
        ControlKind::Control => "normal",
        ControlKind::Finish => "finish",
        ControlKind::CrossingPoint => "crossing-point",
        ControlKind::MapExchange => "map-exchange",
        ControlKind::EndOfMarkedRoute => {
            return Err(PpenWriteError::Unsupported(format!(
                "{what} is the end of a marked route, which Purple Pen does not have"
            )));
        }
    };
    let mut kids = Vec::new();
    if c.kind == ControlKind::Control {
        if c.code.is_empty() {
            return Err(PpenWriteError::Invalid(
                "a normal control has no code".into(),
            ));
        }
        kids.push(text_el("code", &c.code, &what)?);
    }
    let p = c
        .position
        .as_ref()
        .ok_or_else(|| PpenWriteError::Invalid(format!("{what} has no location")))?;
    kids.push(point_el("location", p, &what)?);
    match (&c.description, directive_symbols(c.kind, map_issue)) {
        (Some(d), _) => kids.extend(description_elements(c, d, standard, &what, map_issue)?),
        // Purple Pen fails on a finish, crossing point or map issue point without a symbol.
        (None, Some(symbols)) => kids.push(directive_element(symbols[0])),
        (None, None) => {}
    }
    kids.extend(punch);
    for (scale, (g, _)) in gaps {
        if !g.is_empty() {
            kids.push(circle_gaps_element(*scale, g, &what)?);
        }
    }
    kids.extend(after);
    let mut attrs = vec![("id", id.to_string()), ("kind", kind.into())];
    if let Some(at) = extra.and_then(|x| x.map_issue)
        && map_issue
    {
        attrs.push(("map-issue-location", at.as_str().into()));
    }
    if c.kind == ControlKind::CrossingPoint {
        // Required by `ControlPoint.ReadAttributesAndContent`; the model keeps no orientation, and 0 is
        // Purple Pen's own for a new crossing point.
        attrs.push(("orientation", "0".into()));
    }
    Ok(el("control", attrs, children(kids)))
}

/// `<circle-gaps scale=K>start:stop,…</circle-gaps>` (`CircleGap.EncodeGaps`).
fn circle_gaps_element(
    scale: i64,
    gaps: &[(f64, f64)],
    what: &str,
) -> Result<Element, PpenWriteError> {
    let pairs = gaps
        .iter()
        .map(|(a, b)| {
            Ok(format!(
                "{}:{}",
                num(*a, &format!("{what} circle gap"))?,
                num(*b, &format!("{what} circle gap"))?
            ))
        })
        .collect::<Result<Vec<_>, PpenWriteError>>()?;
    Ok(el(
        "circle-gaps",
        vec![("scale", scale.to_string())],
        Body::Text(pairs.join(",")),
    ))
}

/// `<description box="all" iof-2004-ref=…>`: the one symbol of a finish, crossing point or map issue point.
fn directive_element(symbol: &str) -> Element {
    el(
        "description",
        vec![("box", "all".into()), ("iof-2004-ref", symbol.into())],
        Body::Empty,
    )
}

/// The `description` elements of a control: box `all` with the one symbol of a finish, crossing point or map
/// issue point, else one per column C to H with a symbol, and the column F text as the text of box F. Purple
/// Pen keeps one symbol for those three kinds and reads box D to H there as an error, and it allows column F
/// text only at normal controls and starts (`ControlPoint.Validate`); anything else is refused. The one symbol
/// is Purple Pen's for a new control when the description has none, and a symbol Purple Pen does not offer
/// for the kind is refused ([`directive_symbols`]), as is a combination symbol in column C or G
/// ([`COMBINATION_SYMBOLS`]): Purple Pen throws on both once the file is open.
fn description_elements(
    c: &Control<RawPoint>,
    d: &Description,
    standard: &str,
    what: &str,
    map_issue: bool,
) -> Result<Vec<Element>, PpenWriteError> {
    if d.standard != standard {
        return Err(PpenWriteError::Invalid(format!(
            "{what} has descriptions in the standard {}, the file states {standard}",
            d.standard
        )));
    }
    let symbol = |s: &Option<String>| -> Result<Vec<(&'static str, String)>, PpenWriteError> {
        match s {
            Some(s) => {
                text_ok(s, what)?;
                Ok(vec![("iof-2004-ref", s.clone())])
            }
            None => Ok(Vec::new()),
        }
    };
    if let Some(symbols) = directive_symbols(c.kind, map_issue) {
        if d.columns[1..].iter().any(Option::is_some) || d.column_f_text.is_some() {
            return Err(PpenWriteError::Unsupported(format!(
                "{what} is a finish, crossing point or map issue point, which has one description symbol \
                 (column C) in Purple Pen"
            )));
        }
        let s = d.columns[0].as_deref().unwrap_or(symbols[0]);
        if !symbols.contains(&s) {
            return Err(PpenWriteError::Invalid(format!(
                "{what} has the description symbol {s}; Purple Pen offers only {} for a {} and fails on \
                 any other symbol once the file is open",
                symbols.join(", "),
                if map_issue {
                    "map issue point"
                } else if c.kind == ControlKind::Finish {
                    "finish"
                } else {
                    "crossing point"
                }
            )));
        }
        return Ok(vec![directive_element(s)]);
    }
    for (i, column) in [(0, 'C'), (4, 'G')] {
        if let Some(s) = d.columns[i].as_deref()
            && (COMBINATION_SYMBOLS.contains(&s) || (column == 'C' && s == "11.15"))
        {
            return Err(PpenWriteError::Invalid(format!(
                "{what} has the combination symbol {s} in column {column}; Purple Pen fails on it there once \
                 the file is open"
            )));
        }
    }
    if d.column_f_text.is_some() && !matches!(c.kind, ControlKind::Control | ControlKind::Start) {
        return Err(PpenWriteError::Unsupported(format!(
            "{what} has column F text; Purple Pen allows that only at normal controls and starts"
        )));
    }
    let mut out = Vec::new();
    for (i, col) in d.columns.iter().enumerate() {
        let text = if i == 3 {
            d.column_f_text.as_ref()
        } else {
            None
        };
        if col.is_none() && text.is_none() {
            continue;
        }
        let mut attrs = vec![("box", char::from(b'C' + i as u8).to_string())];
        attrs.extend(symbol(col)?);
        let body = match text {
            Some(t) => {
                text_ok(t, what)?;
                Body::Text(t.clone())
            }
            None => Body::Empty,
        };
        out.push(el("description", attrs, body));
    }
    Ok(out)
}

/// `<course>`: id, kind and order; name, secondary title, first course-control and options.
fn course_element(
    c: &Course<RawPoint>,
    id: u32,
    order: usize,
    first: Option<u32>,
) -> Result<Element, PpenWriteError> {
    let what = format!("course {}", c.name);
    let kind = match c.kind {
        CourseKind::Normal => "normal",
        CourseKind::Score => "score",
    };
    let mut kids = vec![text_el("name", &c.name, &what)?];
    if let Some(t) = &c.secondary_title {
        kids.push(text_el("secondary-title", t, &what)?);
    }
    if c.first_control_number == 0 {
        return Err(PpenWriteError::Invalid(format!(
            "{what} has a first control number below 1"
        )));
    }
    if let Some(f) = first {
        let mut attrs = vec![("course-control", f.to_string())];
        if c.first_control_number != 1 {
            attrs.push(("control-number", c.first_control_number.to_string()));
        }
        kids.push(el("first", attrs, Body::Empty));
    }
    // `options/@print-scale` is required by `Course.ReadAttributesAndContent`: without a hint it is Purple
    // Pen's default. The element itself is written only when the course has something for it.
    let mut options = vec![(
        "print-scale",
        match c.print_scale_hint {
            Some(0) => {
                return Err(PpenWriteError::Invalid(format!(
                    "{what} has a print scale of 0"
                )));
            }
            Some(s) => s.to_string(),
            None => num(DEFAULT_PRINT_SCALE, "default print scale")?,
        },
    )];
    if let Some(v) = c.climb_m {
        if v < 0.0 {
            return Err(PpenWriteError::Invalid(format!(
                "{what} has a negative climb"
            )));
        }
        options.push(("climb", num(v, &format!("{what} climb"))?));
    }
    if let Some(v) = c.load {
        options.push(("load", v.to_string()));
    }
    if let Some(v) = c.length_m {
        if v <= 0.0 {
            return Err(PpenWriteError::Invalid(format!(
                "{what} has a length that is not positive"
            )));
        }
        options.push(("course-length", num(v, &format!("{what} length"))?));
    }
    if c.hide_from_reports {
        options.push(("hide-from-reports", "true".into()));
    }
    // Only a score course has the attribute, and column A is what a file without it means.
    if c.kind == CourseKind::Score {
        match c.score_column {
            ScoreColumn::A => {}
            ScoreColumn::B => options.push(("score-column", "B".into())),
            ScoreColumn::H => options.push(("score-column", "H".into())),
            ScoreColumn::None => options.push(("score-column", "none".into())),
        }
    }
    if c.print_scale_hint.is_some() || options.len() > 1 {
        // Required too (`EventDBUtil.ReadDescriptionKindAttribute` has no default); the model keeps no
        // description kind, and symbols is what Purple Pen gives a new course.
        options.push(("description-kind", DEFAULT_DESCRIPTION_KIND.into()));
        kids.push(el("options", options, Body::Empty));
    }
    Ok(el(
        "course",
        vec![
            ("id", id.to_string()),
            ("kind", kind.into()),
            ("order", order.to_string()),
        ],
        children(kids),
    ))
}

/// `<course-control>`: id, control, map exchange and flip, points; next and number location. `exchange` says that the
/// stop is a map exchange (see [`exchange`]), the only place a map flip can be.
fn course_control_element(
    id: u32,
    control: u32,
    stop: &Stop,
    exchange: bool,
    next: Option<u32>,
    lines: Option<&StopExtras>,
) -> Result<Element, PpenWriteError> {
    course_control_element_split(id, control, stop, exchange, next, lines, None)
}

/// The fork or loop a course-control is a member of, with the ids of its end and members.
struct SplitOut {
    kind: SplitKind,
    end: u32,
    members: Vec<u32>,
}

/// [`course_control_element`] for a course-control that may be a member of a fork or loop (`variation`,
/// `variation-end` and the `<variation>` children).
fn course_control_element_split(
    id: u32,
    control: u32,
    stop: &Stop,
    exchange: bool,
    next: Option<u32>,
    lines: Option<&StopExtras>,
    split: Option<&SplitOut>,
) -> Result<Element, PpenWriteError> {
    let mut attrs = vec![("id", id.to_string()), ("control", control.to_string())];
    if let Some(s) = split {
        attrs.push((
            "variation",
            match s.kind {
                SplitKind::Fork => "fork",
                SplitKind::Loop => "loop",
            }
            .into(),
        ));
        attrs.push(("variation-end", s.end.to_string()));
    }
    if exchange {
        attrs.push(("map-exchange", "true".into()));
        if stop.map_flip {
            attrs.push(("map-flip", "true".into()));
        }
    }
    if let Some(p) = stop.points {
        attrs.push(("points", p.to_string()));
    }
    let mut kids = Vec::new();
    if let Some(n) = next {
        kids.push(el(
            "next",
            vec![("course-control", n.to_string())],
            Body::Empty,
        ));
    }
    if let Some(s) = split {
        for m in &s.members {
            kids.push(el(
                "variation",
                vec![("course-control", m.to_string())],
                Body::Empty,
            ));
        }
    }
    if let Some(o) = stop.number_text_at {
        let what = format!("number location of control {}", stop.control);
        kids.push(el(
            "number-location",
            vec![
                ("x", num(o.dx_mm, &format!("{what} x"))?),
                ("y", num(o.dy_mm, &format!("{what} y"))?),
            ],
            Body::Empty,
        ));
    }
    if let Some(l) = lines {
        let what = format!("a visit of control {}", stop.control);
        kids.extend(extras::text_line_elements(
            l.text_before.as_deref(),
            l.text_after.as_deref(),
            &what,
        )?);
    }
    Ok(el("course-control", attrs, children(kids)))
}

/// `<leg>`: id, start and end control; flagging, bends and gaps (start and length along the leg).
fn leg_element(
    id: u32,
    from: u32,
    to: u32,
    leg: &Leg<RawPoint>,
    flagging: bool,
    part: Option<LegFlagPart<RawPoint>>,
) -> Result<Element, PpenWriteError> {
    let what = format!("leg from control id {from} to {to}");
    let mut kids = Vec::new();
    if flagging {
        kids.push(el("flagging", vec![("kind", "all".into())], Body::Empty));
    } else if let Some(p) = part {
        let kind = match p.kind {
            LegFlagKind::Beginning => "beginning-part",
            LegFlagKind::End => "end-part",
            LegFlagKind::IssuePointMiddle => "map-issue-middle",
        };
        kids.push(el(
            "flagging",
            vec![
                ("kind", kind.into()),
                ("x", num(p.at.x_mm, &format!("{what} flagging x"))?),
                ("y", num(p.at.y_mm, &format!("{what} flagging y"))?),
            ],
            Body::Empty,
        ));
    }
    if !leg.bends.is_empty() {
        let bends = leg
            .bends
            .iter()
            .map(|p| point_el("location", p, &format!("{what} bend")))
            .collect::<Result<Vec<_>, _>>()?;
        kids.push(el("bends", Vec::new(), children(bends)));
    }
    if !leg.gaps.is_empty() {
        let gaps = leg
            .gaps
            .iter()
            .map(|(a, b)| {
                Ok(el(
                    "gap",
                    vec![
                        ("start", num(*a, &format!("{what} gap start"))?),
                        ("length", num(b - a, &format!("{what} gap length"))?),
                    ],
                    Body::Empty,
                ))
            })
            .collect::<Result<Vec<_>, PpenWriteError>>()?;
        kids.push(el("gaps", Vec::new(), children(gaps)));
    }
    Ok(el(
        "leg",
        vec![
            ("id", id.to_string()),
            ("start-control", from.to_string()),
            ("end-control", to.to_string()),
        ],
        children(kids),
    ))
}

/// `<special-object>`: id and kind; for a text its font and box, for a line its appearance; the locations and
/// the courses (`all`, or the ids in `courses`).
fn special_element(
    s: &Special<RawPoint>,
    id: u32,
    courses: &Option<Vec<u32>>,
    (styles, index): (&SpecialStyles, usize),
) -> Result<Element, PpenWriteError> {
    let unsupported = |m: &str| Err(PpenWriteError::Unsupported(m.to_string()));
    fn one_ring<'r>(
        rings: &'r [Vec<RawPoint>],
        kind: &str,
    ) -> Result<&'r [RawPoint], PpenWriteError> {
        match rings {
            [ring] => Ok(ring.as_slice()),
            _ => Err(PpenWriteError::Unsupported(format!(
                "a {kind} special object with {} rings; Purple Pen keeps exactly one",
                rings.len()
            ))),
        }
    }
    let corners: [RawPoint; 2];
    let (kind, points): (&str, &[RawPoint]) = match s {
        Special::FirstAid { pt, .. } => ("first-aid", std::slice::from_ref(pt)),
        Special::Water { pt, .. } => ("water", std::slice::from_ref(pt)),
        Special::RegistrationMark { pt, .. } => ("registration-mark", std::slice::from_ref(pt)),
        Special::OptionalCrossing { pt, .. } => {
            ("optional-crossing-point", std::slice::from_ref(pt))
        }
        Special::ForbiddenRoute { path, .. } => match path.as_slice() {
            [_] => ("forbidden-route", path.as_slice()),
            _ => {
                return unsupported(&format!(
                    "a forbidden route of {} points; Purple Pen marks one with a single cross",
                    path.len()
                ));
            }
        },
        Special::Boundary { path, .. } => ("boundary", path.as_slice()),
        Special::Line { path, .. } => ("line", path.as_slice()),
        Special::OutOfBounds { rings, .. } => ("out-of-bounds", one_ring(rings, "out-of-bounds")?),
        Special::Dangerous { rings, .. } => ("dangerous-area", one_ring(rings, "dangerous-area")?),
        Special::WhiteOut { rings, .. } => ("white-out", one_ring(rings, "white-out")?),
        Special::TemporaryConstruction { rings, .. } => (
            "temporary-construction",
            one_ring(rings, "temporary-construction")?,
        ),
        Special::Image { from, to, .. } => {
            corners = [*from, *to];
            ("image", &corners[..])
        }
        Special::Descriptions { from, to, .. } => {
            corners = [*from, *to];
            ("descriptions", &corners[..])
        }
        Special::Rectangle { from, to, .. } => {
            corners = [*from, *to];
            ("rectangle", &corners[..])
        }
        Special::Ellipse { from, to, .. } => {
            corners = [*from, *to];
            ("ellipse", &corners[..])
        }
        Special::Text {
            pt, text, size_mm, ..
        } => {
            // The box runs from the corner to the right and down (the file's y points up).
            let (w, h) = styles
                .texts
                .get(&index)
                .and_then(|t| t.box_mm)
                .unwrap_or_else(|| estimated_box(text, *size_mm));
            corners = [
                *pt,
                RawPoint {
                    x_mm: pt.x_mm + w,
                    y_mm: pt.y_mm - h,
                },
            ];
            ("text", &corners[..])
        }
        Special::MarkedRoute { .. } => {
            return unsupported("a marked route special object, which Purple Pen does not have");
        }
    };
    // `Special.Validate`: lines and areas need at least 2 points.
    let lines = matches!(
        s,
        Special::Boundary { .. }
            | Special::Line { .. }
            | Special::OutOfBounds { .. }
            | Special::Dangerous { .. }
            | Special::TemporaryConstruction { .. }
            | Special::WhiteOut { .. }
    );
    if points.is_empty() || (lines && points.len() < 2) {
        let n = points.len();
        return Err(PpenWriteError::Invalid(format!(
            "a {kind} special object with {n} point{}; Purple Pen draws it from at least 2 points",
            if n == 1 { "" } else { "s" }
        )));
    }
    let what = format!("special object {id}");
    let mut attrs = vec![("id", id.to_string()), ("kind", kind.to_string())];
    let mut kids = Vec::new();
    match s {
        Special::OptionalCrossing {
            orientation_deg,
            stretch,
            ..
        } => {
            attrs.push((
                "orientation",
                num(*orientation_deg, &format!("{what} orientation"))?,
            ));
            if let Some(v) = stretch {
                attrs.push(("stretch", num(*v, &format!("{what} stretch"))?));
            }
        }
        Special::Text { text, size_mm, .. } => {
            let style = styles.texts.get(&index).cloned().unwrap_or_default();
            kids.push(text_el("text", text, &format!("{what} text"))?);
            text_ok(&style.font, &format!("{what} font"))?;
            let mut font = vec![
                ("name", style.font.clone()),
                ("bold", style.bold.to_string()),
                ("italic", style.italic.to_string()),
            ];
            if !style.auto_size {
                font.push(("height", num(*size_mm, &format!("{what} font height"))?));
            }
            kids.push(el("font", font, Body::Empty));
            if let Some(c) = &style.color {
                kids.push(el(
                    "appearance",
                    vec![("color", color_text(c, &what)?)],
                    Body::Empty,
                ));
            }
        }
        Special::Image {
            format,
            data_base64,
            ..
        } => {
            base64_ok(data_base64, &what)?;
            text_ok(format, &format!("{what} image format"))?;
            let mut a = Vec::new();
            if !format.is_empty() {
                a.push(("format", format.clone()));
            }
            kids.push(el("image-data", a, Body::Text(data_base64.clone())));
        }
        Special::Descriptions {
            columns: Some(n), ..
        } => kids.push(el(
            "appearance",
            vec![("columns", n.to_string())],
            Body::Empty,
        )),
        Special::Line { .. } | Special::Rectangle { .. } | Special::Ellipse { .. } => {
            // Without `appearance` Purple Pen draws a line of width 0. A line, rectangle or ellipse with no
            // look of its own gets the values Purple Pen gives a new line
            // (`NormalCourseAppearance.lineSpecial*`).
            let a = styles.lines.get(&index).copied().unwrap_or_default();
            let mut v = vec![
                (
                    "line-kind",
                    match a.kind {
                        LineKind::Single => "single",
                        LineKind::Double => "double",
                        LineKind::Dashed => "dashed",
                    }
                    .to_string(),
                ),
                ("color", color_text(&a.color, &what)?),
                (
                    "line-width",
                    num(a.width_mm, &format!("{what} line width"))?,
                ),
            ];
            if let Some(g) = a.gap_mm {
                v.push(("gap-size", num(g, &format!("{what} gap size"))?));
            }
            if let Some(d) = a.dash_mm {
                v.push(("dash-size", num(d, &format!("{what} dash size"))?));
            }
            if let Special::Rectangle {
                corner_radius_mm, ..
            } = s
            {
                if !(corner_radius_mm.is_finite() && *corner_radius_mm >= 0.0) {
                    return Err(PpenWriteError::Invalid(format!(
                        "{what} has a corner radius that is not a number of 0 or more"
                    )));
                }
                if *corner_radius_mm > 0.0 {
                    v.push((
                        "corner-radius",
                        num(*corner_radius_mm, &format!("{what} corner radius"))?,
                    ));
                }
            }
            kids.push(el("appearance", v, Body::Empty));
        }
        _ => {}
    }
    for p in points {
        kids.push(point_el("location", p, &what)?);
    }
    kids.push(courses_element(courses));
    Ok(el("special-object", attrs, children(kids)))
}

/// The box of a text the file does not hold yet, in mm: wide enough for its longest line at about half the
/// font height per character, and one and a fifth font heights per line.
fn estimated_box(text: &str, size_mm: f64) -> (f64, f64) {
    let lines = text.split('\n').count().max(1);
    let longest = text
        .split('\n')
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0)
        .max(1);
    (
        longest as f64 * size_mm * 0.55,
        lines as f64 * size_mm * 1.2,
    )
}

/// `SpecialColor.ToString`: a name, or four CMYK values separated by commas.
fn color_text(c: &SpecialColor, what: &str) -> Result<String, PpenWriteError> {
    Ok(match c {
        SpecialColor::Black => "black".into(),
        SpecialColor::Purple => "purple".into(),
        SpecialColor::LowerPurple => "lower-purple".into(),
        SpecialColor::Cmyk { c, m, y, k } => {
            if ![c, m, y, k].iter().all(|v| (0.0..=1.0).contains(*v)) {
                return Err(PpenWriteError::Invalid(format!(
                    "{what} has a CMYK colour outside 0 to 1"
                )));
            }
            [c, m, y, k]
                .iter()
                .map(|v| num(**v, &format!("{what} colour")))
                .collect::<Result<Vec<_>, _>>()?
                .join(",")
        }
    })
}

/// Purple Pen decodes `image-data` with `Convert.FromBase64String`: the alphabet, padding only at the end, and
/// a length that is a multiple of 4.
fn base64_ok(data: &str, what: &str) -> Result<(), PpenWriteError> {
    let body = data.trim_end_matches('=');
    let ok = data.len() & 3 == 0
        && data.len() - body.len() <= 2
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/');
    if ok {
        Ok(())
    } else {
        Err(PpenWriteError::Invalid(format!(
            "{what} holds image data that is not base64"
        )))
    }
}

/// `<courses>` of a special object: `all`, or one `course` per id.
fn courses_element(courses: &Option<Vec<u32>>) -> Element {
    match courses {
        None => el("courses", vec![("all", "true".into())], Body::Empty),
        Some(ids) => el(
            "courses",
            Vec::new(),
            children(
                ids.iter()
                    .map(|i| el("course", vec![("course", i.to_string())], Body::Empty))
                    .collect(),
            ),
        ),
    }
}
