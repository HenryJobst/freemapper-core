// SPDX-License-Identifier: AGPL-3.0-or-later

//! Course parts: what a course with map exchanges prints on one sheet each. [`course_parts`] cuts a course into
//! ordinary courses; [`read_ppen_parts`](crate::read_ppen_parts) reads what a `.ppen` says about single parts.
//! Parts count from 1 here, Purple Pen's `part` attributes from 0.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{Control, ControlKind, Course, CourseFilter, CourseKind, Special, Stop};

/// What a part knows of the course it was cut from.
#[derive(Debug, Clone, PartialEq)]
pub struct CoursePart {
    /// The name of the course that was cut (`X`, or `Gabel A`).
    pub course: String,
    /// The number of the part, from 1.
    pub number: u32,
    /// How many parts the course has.
    pub count: u32,
    /// The index of the part's first stop in the whole course.
    pub first_stop: usize,
    /// The numbered controls of the whole course.
    pub controls: usize,
    /// The part ends at a map exchange.
    pub ends_at_exchange: bool,
    /// That map exchange is a map flip.
    pub ends_with_flip: bool,
    /// The finish of the course, to draw without leg and description row (Purple Pen `show-finish`). Never set
    /// on the last part.
    pub finish: Option<Stop>,
}

/// What a `.ppen` says about single parts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartData {
    /// The parts that show the finish, by Purple Pen's course id.
    pub show_finish: BTreeMap<u32, BTreeSet<u32>>,
    /// By index in `RawEvent::specials`, then course name: the parts the object is limited to. A course listed
    /// without `part` has no entry.
    pub specials: BTreeMap<usize, BTreeMap<String, BTreeSet<u32>>>,
}

/// The name of part `number` of `course`: `"<course>-<n>"`.
pub fn part_name(course: &str, number: u32) -> String {
    format!("{course}-{number}")
}

/// The parts of `course` in running order, cut at each map exchange that is neither its first nor its last stop;
/// empty when nothing cuts it. A score course is never cut. `show_finish` holds the numbers of the parts that
/// show the finish.
pub fn course_parts<P: Clone>(
    course: &Course<P>,
    controls: &[Control<P>],
    show_finish: &BTreeSet<u32>,
) -> Vec<Course<P>> {
    if course.kind == CourseKind::Score {
        return Vec::new();
    }
    let by_code: HashMap<&str, &Control<P>> =
        controls.iter().map(|c| (c.code.as_str(), c)).collect();
    let control = |s: &Stop| by_code.get(s.control.as_str()).copied();
    let kind = |s: &Stop| s.kind.or_else(|| control(s).map(|c| c.kind));
    let last = course.stops.len().saturating_sub(1);
    let cuts: Vec<usize> = (1..last)
        .filter(|&i| kind(&course.stops[i]) == Some(ControlKind::MapExchange))
        .collect();
    if cuts.is_empty() {
        return Vec::new();
    }
    let numbered: Vec<bool> = course
        .stops
        .iter()
        .map(|s| control(s).is_some_and(|c| s.is_numbered(c)))
        .collect();
    let total = numbered.iter().filter(|n| **n).count();
    let finish = course
        .stops
        .last()
        .filter(|s| kind(s) == Some(ControlKind::Finish));
    let count = cuts.len() + 1;
    let starts = std::iter::once(0).chain(cuts.iter().copied());
    let ends = cuts.iter().copied().chain([last]);
    let mut before = 0;
    let mut seen = 0;
    starts
        .zip(ends)
        .zip(1u32..)
        .map(|((first, end), number)| {
            before += numbered[seen..first].iter().filter(|n| **n).count();
            seen = first;
            let ends_at_exchange = end < last;
            Course {
                id: course.id,
                name: part_name(&course.name, number),
                family: course.family.clone(),
                kind: course.kind,
                legs: course
                    .legs
                    .iter()
                    .skip(first)
                    .take(end - first)
                    .cloned()
                    .collect(),
                stops: course.stops[first..=end].to_vec(),
                climb_m: course.climb_m,
                length_m: course.length_m,
                print_scale_hint: course.print_scale_hint,
                course_obj_ratio: course.course_obj_ratio,
                secondary_title: course.secondary_title.clone(),
                load: course.load,
                hide_from_reports: course.hide_from_reports,
                first_control_number: course
                    .first_control_number
                    .saturating_add(u32::try_from(before).unwrap_or(u32::MAX)),
                score_column: course.score_column,
                part: Some(CoursePart {
                    course: course.name.clone(),
                    number,
                    count: u32::try_from(count).unwrap_or(u32::MAX),
                    first_stop: first,
                    controls: total,
                    ends_at_exchange,
                    ends_with_flip: ends_at_exchange && course.stops[end].map_flip,
                    finish: finish
                        .filter(|_| ends_at_exchange && show_finish.contains(&number))
                        .cloned(),
                }),
            }
        })
        .collect()
}

/// Lets the special objects of `part`'s course apply to `part` where `data` does not limit them to other parts:
/// [`Course::filter_name`] is added to every [`CourseFilter::Only`] list that holds that course (once), and
/// [`CourseFilter::All`] stays as it is. `limits` is the name under which `data` lists the course, which for a
/// variation is its base course. A whole course is given nothing.
pub fn share_part_specials<P>(
    specials: &mut [Special<P>],
    data: &PartData,
    limits: &str,
    part: &Course<P>,
) {
    let Some(p) = &part.part else {
        return;
    };
    let name = part.filter_name();
    for (i, s) in specials.iter_mut().enumerate() {
        let elsewhere = data
            .specials
            .get(&i)
            .and_then(|by_course| by_course.get(limits))
            .is_some_and(|parts| !parts.contains(&p.number));
        if let CourseFilter::Only(names) = s.courses_mut()
            && !elsewhere
            && names.contains(&p.course)
            && !names.iter().any(|n| *n == name)
        {
            names.push(name.to_string());
        }
    }
}

impl<P> Course<P> {
    /// The name special objects know this course by: its own name, and for a part one that no course of a file
    /// has (the separator U+001F is not allowed in XML), so that a course that happens to be called like a part
    /// shares no object with it.
    pub fn filter_name(&self) -> Cow<'_, str> {
        match &self.part {
            None => Cow::Borrowed(&self.name),
            Some(p) => Cow::Owned(format!("{}\u{1F}{}", p.course, p.number)),
        }
    }
}
