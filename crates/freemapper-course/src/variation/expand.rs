// SPDX-License-Identifier: AGPL-3.0-or-later

//! A variation as an ordinary course: [`VariationCourse::expand`], the control list of all variations and
//! the widening of special objects to the variation names.

use std::collections::HashSet;

use super::{CodeError, SplitKind, VariationCourse, make_leg};
use crate::model::{Course, CourseFilter, MAX_STOPS_PER_COURSE, RawPoint, Special};

/// The name a variation sheet carries: `"<course> <code>"`.
pub fn variation_name(course: &str, code: &str) -> String {
    format!("{course} {code}")
}

/// Lets the special objects that name `course` also apply to its variation `variation`: the name is added
/// to every [`CourseFilter::Only`] list that holds `course` (once), and [`CourseFilter::All`] stays as it is.
pub fn share_specials<P>(specials: &mut [Special<P>], course: &str, variation: &str) {
    for s in specials {
        if let CourseFilter::Only(names) = s.courses_mut()
            && names.iter().any(|n| n == course)
            && !names.iter().any(|n| n == variation)
        {
            names.push(variation.to_string());
        }
    }
}

impl VariationCourse {
    /// The variation `code` as an ordinary course, as the plain reader would give it for a course with
    /// these stops: the name is `"<course> <code>"`, the family the course's name, and the stops, legs and
    /// circle gaps are those of the path. The length is left out (a sheet measures it along the path).
    /// Every expansion carries the base course's `id` (Purple Pen's id of the whole course), so two variations
    /// of one course have the same id: a caller must not key them by it, but by `name`. A code the course does
    /// not have is [`CodeError::Unknown`] (which echoes the code as typed: cap its length before showing it), a route past
    /// [`MAX_STOPS_PER_COURSE`] stops [`CodeError::TooLong`].
    ///
    /// Purple Pen's note about a partly flagged leg (the reader's `CourseNote::UnknownElement`) is not
    /// repeated here: the expansion has no note list, and the plain reader already noted it once for the
    /// file. Each leg copies its bends and gaps; the copies are bounded by the number of stops, which is
    /// bounded by the course-controls the reader accepted.
    pub fn expand(&self, code: &str) -> Result<Course<RawPoint>, CodeError> {
        let visited = self.route(code)?;
        let stops = visited
            .iter()
            .map(|&i| self.nodes[i].stop.clone())
            .collect();
        let legs = visited
            .windows(2)
            .map(|w| {
                let (a, b) = (&self.nodes[w[0]], &self.nodes[w[1]]);
                let spec = self.legs.get(&(a.control_id, b.control_id));
                make_leg(self.ends[&a.control_id], self.ends[&b.control_id], spec).0
            })
            .collect();
        Ok(Course {
            id: self.id,
            name: variation_name(&self.name, code),
            family: Some(self.name.clone()),
            kind: self.kind,
            legs,
            stops,
            climb_m: self.climb_m,
            length_m: None,
            print_scale_hint: self.print_scale_hint,
            course_obj_ratio: self.course_obj_ratio,
            secondary_title: self.secondary_title.clone(),
            load: self.load,
            hide_from_reports: self.hide_from_reports,
            first_control_number: self.first_control_number,
            score_column: self.score_column,
            part: None,
        })
    }

    /// Purple Pen's ids of the course-controls the variation `code` runs through, one per stop of
    /// [`expand`](Self::expand) and in the same order. They are the keys of
    /// [`DescriptionTexts::visits`](crate::DescriptionTexts). The errors are those of `expand`.
    pub fn visits(&self, code: &str) -> Result<Vec<i64>, CodeError> {
        let route = self.route(code)?;
        Ok(route.into_iter().map(|i| self.nodes[i].cc).collect())
    }

    /// The nodes the variation `code` visits, in running order.
    fn route(&self, code: &str) -> Result<Vec<usize>, CodeError> {
        let path = self.variation_path(code)?;
        let mut chosen = path.into_iter();
        let mut visited: Vec<usize> = Vec::new();
        let mut cur = Some(0);
        while let Some(n) = cur {
            // At a group the route takes the member the path names; elsewhere the node itself.
            let at = if self.nodes[n].split.is_some() {
                let cc = chosen.next();
                // `variation_path` came from the same walk, so the path always names a node.
                self.nodes
                    .iter()
                    .position(|m| Some(m.cc) == cc)
                    .unwrap_or(n)
            } else {
                n
            };
            visited.push(at);
            self.check_len(visited.len(), code)?;
            cur = self.nodes[at].next;
        }
        Ok(visited)
    }

    /// Refuses a route of `len` stops past [`MAX_STOPS_PER_COURSE`].
    fn check_len(&self, len: usize, code: &str) -> Result<(), CodeError> {
        if len > MAX_STOPS_PER_COURSE {
            return Err(CodeError::TooLong {
                course: self.name.clone(),
                code: code.to_string(),
                cap: MAX_STOPS_PER_COURSE,
            });
        }
        Ok(())
    }

    /// The code of every control any variation visits, each once, in the order of the combined walk that
    /// letters the branches (the stops of a group's members, then the branches of the other members, then
    /// the branch of the member the trunk arrives at, then the rest of the course).
    pub fn controls(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        self.collect(Some(0), None, &mut |i| {
            let code = &self.nodes[i].stop.control;
            if seen.insert(code.clone()) {
                out.push(code.clone());
            }
        });
        out
    }

    /// The combined walk from `start` to `stop` (exclusive), handing every node to `visit`.
    fn collect(&self, start: Option<usize>, stop: Option<usize>, visit: &mut dyn FnMut(usize)) {
        let mut cur = start;
        while let Some(n) = cur {
            if Some(n) == stop {
                return;
            }
            let Some(g) = self.nodes[n].split else {
                visit(n);
                cur = self.nodes[n].next;
                continue;
            };
            let s = &self.splits[g];
            for &m in &s.members {
                visit(m);
            }
            match s.kind {
                SplitKind::Fork => {
                    for &m in s.members.iter().filter(|&&m| m != n) {
                        self.collect(self.nodes[m].next, Some(s.end), visit);
                    }
                    self.collect(self.nodes[n].next, Some(s.end), visit);
                    cur = Some(s.end);
                }
                SplitKind::Loop => {
                    for &m in &s.members[1..] {
                        self.collect(self.nodes[m].next, Some(n), visit);
                    }
                    cur = self.nodes[n].next;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_ppen_with_variations;

    #[test]
    fn a_route_past_the_stop_cap_is_refused() {
        let src = std::fs::read(format!(
            "{}/tests/fixtures/courses/fork.ppen",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let (_, mut v) = read_ppen_with_variations(&src).unwrap();
        let c = v.courses.remove(0);
        assert_eq!(c.check_len(MAX_STOPS_PER_COURSE, "A"), Ok(()));
        assert_eq!(
            c.check_len(MAX_STOPS_PER_COURSE + 1, "A"),
            Err(CodeError::TooLong {
                course: "Gabel".into(),
                code: "A".into(),
                cap: MAX_STOPS_PER_COURSE,
            })
        );
    }
}
