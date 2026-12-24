// SPDX-License-Identifier: AGPL-3.0-or-later

//! The texts of a Purple Pen control description: which form a course prints ([`DescriptionKind`]), own texts and
//! text lines of controls, text lines of single visits, and own texts of symbols. [`DescriptionTexts`] holds them
//! beside the event (core ADR 0065), for a program that draws the description.
//!
//! [`PpenExtras`](crate::PpenExtras) holds the same texts for the writers, keyed by positions in the event. A
//! printed variation is no course of that event, so this reader keys by what a variation keeps: the control code
//! and the id of the course-control ([`VariationCourse::visits`](crate::VariationCourse::visits)).

use std::collections::BTreeMap;

use crate::extras::{CustomSymbol, StopExtras};

/// What the description of a course shows (`options/@description-kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum DescriptionKind {
    /// Symbols in the columns C to H.
    #[default]
    Symbols,
    /// A sentence in place of the columns C to H.
    Text,
    /// Symbols, and the sentence in a column right of them.
    SymbolsAndText,
}

/// The texts of one control, for every course that visits it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ControlTexts {
    /// `description-text`: replaces the sentence made from the symbols.
    pub description: Option<String>,
    /// `description-text-line` with `location="before"`; `|` separates lines.
    pub before: Option<String>,
    /// `description-text-line` with `location="after"`; `|` separates lines.
    pub after: Option<String>,
}

/// Everything a `.ppen` says about the texts of its descriptions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DescriptionTexts {
    /// By Purple Pen's id of the course, courses with forks and loops included.
    pub kinds: BTreeMap<u32, DescriptionKind>,
    /// Own texts of symbols, in file order.
    pub symbols: Vec<CustomSymbol>,
    /// By the code the readers give the control; only controls with a text.
    pub controls: BTreeMap<String, ControlTexts>,
    /// The text lines of one visit, by the id of its course-control; only visits with a text.
    pub visits: BTreeMap<i64, StopExtras>,
    /// The course-control of each stop, by the id of the course. A course with forks or loops is missing: its
    /// variations have [`VariationCourse::visits`](crate::VariationCourse::visits).
    pub stops: BTreeMap<u32, Vec<i64>>,
}
