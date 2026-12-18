// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a Purple Pen event keeps beyond the courses, which the model of an event ([`RawEvent`](crate::RawEvent))
//! does not carry: punch patterns and the punch card, own texts and text lines of the description sheet, custom
//! symbol texts, the description standard and language, the look of the course (`course-appearance`) and a map
//! issue point's place. [`PpenExtras`] holds it beside the event, the way [`SpecialStyles`](crate::SpecialStyles)
//! holds the look of special objects (core ADR 0060): no struct or function of the event changes, so code that
//! builds an event keeps compiling.
//!
//! [`read_ppen_full`](crate::read_ppen_full) fills it; [`write_ppen_full`](crate::write_ppen_full) and
//! [`write_ppen_patch_full`](crate::write_ppen_patch_full) write it. Names follow the attributes of
//! `src/PurplePenCore/EventDB.cs` at the commit the `.ppen` reader names.
//!
//! The keys are positions in the event the extras belong to: a control by its index in
//! [`CourseEvent::controls`](crate::CourseEvent), a stop by the index of its course and its own index in
//! [`Course::stops`](crate::Course). A caller that reorders the event moves the keys with it.
//!
//! What a missing value means differs by what is missing, and each field says so: a `None` in
//! [`EventExtras`] keeps what the file has; an entry in [`PpenExtras::controls`] or [`PpenExtras::stops`] is the
//! whole truth for that object.

use std::collections::BTreeMap;

use crate::model::ItemScaling;

/// Longest own text, text line or custom symbol text, in characters. The reader refuses a longer one, and so
/// does the writer.
pub const MAX_EXTRA_TEXT_CHARS: usize = 10_000;
/// Most custom symbol texts (`custom-symbol-text`) in one event, and most `text` children over all of them.
pub const MAX_SYMBOL_TEXTS: usize = 4_096;
/// Largest punch pattern edge, in dots. Purple Pen draws 7 by 7; the limit keeps a file from asking for a
/// huge grid.
pub const MAX_PUNCH_SIZE: u8 = 32;

/// Everything of an event that the model leaves out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PpenExtras {
    /// Settings of the whole event.
    pub event: EventExtras,
    /// Per control, by its index in the event's `controls`.
    pub controls: BTreeMap<usize, ControlExtras>,
    /// Per stop, by (index of the course, index of the stop).
    pub stops: BTreeMap<(usize, usize), StopExtras>,
}

impl PpenExtras {
    /// No extras at all: a writer then writes what it always did.
    pub fn is_empty(&self) -> bool {
        *self == PpenExtras::default()
    }
}

/// The settings of the whole event (the `event` element). On writing, a `None` field keeps what the file has
/// (from scratch: what the writer always wrote); a `Some` makes the file say exactly that.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EventExtras {
    /// `standards/@description`, such as `"2004"` or `"2018"`. From scratch it replaces
    /// [`ScratchOptions::description_standard`](crate::ScratchOptions); the descriptions of the controls
    /// are the caller's to keep in step.
    pub description_standard: Option<String>,
    /// `descriptions/@lang`, such as `"en"`. From scratch it replaces
    /// [`ScratchOptions::description_lang`](crate::ScratchOptions).
    pub description_lang: Option<String>,
    /// `course-appearance` and the colour settings of `descriptions` and `ocad`.
    pub appearance: Option<Appearance>,
    /// `punch-card`.
    pub punch_card: Option<PunchCard>,
    /// The `custom-symbol-text` elements. `Some(vec![])` removes every one the file has; `None` keeps them.
    pub symbol_texts: Option<Vec<CustomSymbol>>,
}

/// A description symbol with texts of its own (`custom-symbol-text`), as the sheet shows them in place of the
/// built-in ones.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSymbol {
    /// `iof-2004-ref`: the symbol, for example `"6.2"`.
    pub iof_ref: String,
    /// `show-key`: the key of the sheet lists the symbol with its texts.
    pub show_key: bool,
    pub texts: Vec<SymbolText>,
}

/// One text of a [`CustomSymbol`], for a language and grammar form.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolText {
    /// `lang`, such as `"en"`.
    pub lang: String,
    /// `plural`.
    pub plural: bool,
    /// `gender`; empty when the file gives none.
    pub gender: String,
    /// `case`; empty when the file gives none.
    pub case: String,
    /// `modified-case`; empty when the file gives none.
    pub modified_case: String,
    pub text: String,
}

/// The punch card (`punch-card`): the layout of the card the sheet shows. An absent value stays absent, so
/// that Purple Pen keeps its default.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PunchCard {
    pub rows: Option<u32>,
    pub columns: Option<u32>,
    pub left_to_right: Option<bool>,
    pub top_to_bottom: Option<bool>,
}

/// The punch pattern of a control (`punch-pattern`): a square grid of dots, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct PunchPattern {
    /// Dots per row and column, 1 to [`MAX_PUNCH_SIZE`].
    pub size: u8,
    /// `size * size` entries, row by row, top row first; `true` is a punched dot.
    pub dots: Vec<bool>,
}

/// What an entry for a control holds. On writing, an entry is the whole truth for the control: a `None`
/// removes the element; a control without an entry keeps what the file has.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControlExtras {
    pub punch: Option<PunchPattern>,
    /// `description-text`: the control's own text for the description sheet.
    pub description_text: Option<String>,
    /// `description-text-line` with `location="before"`: a line above the control's row.
    pub text_before: Option<String>,
    /// `description-text-line` with `location="after"`: a line below the control's row.
    pub text_after: Option<String>,
    /// The control is a map issue point (`kind="map-issue"`), with its place in a leg. Only a control of kind
    /// `Start` takes it; the reader reads a map issue point as a start.
    pub map_issue: Option<MapIssueAt>,
}

/// What an entry for a stop holds: the text lines of one visit of a control (`course-control`). An entry is the
/// whole truth for the stop.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StopExtras {
    pub text_before: Option<String>,
    pub text_after: Option<String>,
}

/// Where a map issue point sits (`control/@map-issue-location`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapIssueAt {
    /// Before the start, the place Purple Pen gives a new one.
    Beginning,
    /// In the middle of a leg.
    Middle,
    /// At the end of a leg.
    End,
}

impl MapIssueAt {
    /// The attribute value.
    pub fn as_str(self) -> &'static str {
        match self {
            MapIssueAt::Beginning => "beginning",
            MapIssueAt::Middle => "middle",
            MapIssueAt::End => "end",
        }
    }
}

/// The look of the course and of the sheet (`course-appearance`, `descriptions/@color`, `ocad/@overprint-colors`).
/// Every field is `None` when the file leaves the attribute out; on writing a `None` keeps the file's value.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Appearance {
    /// `control-circle-size-ratio`.
    pub circle_size_ratio: Option<f64>,
    /// `line-width-ratio`.
    pub line_width_ratio: Option<f64>,
    /// `center-dot-diameter`, in mm.
    pub center_dot_mm: Option<f64>,
    /// `number-size-ratio`.
    pub number_size_ratio: Option<f64>,
    /// `number-bold`.
    pub number_bold: Option<bool>,
    /// `number-font`, `Roboto` or `Arial`.
    pub number_font: Option<String>,
    /// `number-outline-width`, in mm.
    pub number_outline_mm: Option<f64>,
    /// `auto-leg-gap-size`, in mm.
    pub auto_leg_gap_mm: Option<f64>,
    /// `scale-sizes`. Writing it also writes `scale-sizes-circle-gaps="true"`, as Purple Pen does, and keys the
    /// circle gaps of the courses by the new scaling.
    pub scale_sizes: Option<ItemScaling>,
    /// `blend-purple`, `blend-style` and `lower-purple-layer`.
    pub blend: Option<PurpleBlend>,
    /// `purple-cyan`, `-magenta`, `-yellow` and `-black`: the purple of the overprint. Read only when all four
    /// are there.
    pub purple_cmyk: Option<[f64; 4]>,
    /// `descriptions/@color`: the description sheet in purple (`true`) or black (`false`).
    pub descriptions_purple: Option<bool>,
    /// `ocad/@overprint-colors`.
    pub ocad_overprint: Option<bool>,
}

/// How the purple of the overprint meets the map (`blend-purple`, `blend-style`, `lower-purple-layer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurpleBlend {
    /// `blend-purple="false"`: purple covers the map.
    Off,
    /// `blend-purple="true"` with `blend-style="blend"`.
    Blend,
    /// `blend-purple="true"` with `blend-style="layer"`: purple lies below the map layer `map_layer`.
    Layer { map_layer: i32 },
}
