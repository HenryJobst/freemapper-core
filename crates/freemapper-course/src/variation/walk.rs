// SPDX-License-Identifier: AGPL-3.0-or-later

//! Counting, lettering and naming the variations of a [`VariationCourse`] as Purple Pen does
//! (`QueryEvent.GetVariantCodeMapping`, `GetAllVariations` and `GetVariations`, commit
//! `bcd20c43c15a1f7746c68fa1ea9c881228ea5aee`).
//!
//! - **Letters.** Each branch start gets one letter per course, `A` to `Z`, then `a` to `z`. A loop's
//!   exit gets none. The combined walk follows the trunk. At a fork it walks every other member's branch
//!   in list order, then the branch of the member the trunk arrived at, then goes on at the join. At a
//!   loop it walks the bodies in list order, then goes on after the exit. A group takes its letters, in
//!   list order, when this walk first arrives at it.
//! - **Path and code.** A runner's route chooses a member at every fork and runs every body of a loop
//!   once, in some order, before leaving by the exit. The variation path lists the chosen members in
//!   route order, a loop's exit included. The code is the letters of that path, so exits add nothing.
//! - **Count.** Splits one after the other multiply. A fork adds up its branches, and a loop of m
//!   bodies counts m! times the product of its bodies. The arithmetic saturates at `u64::MAX`.
//!
//! The reader accepts some shapes that no Purple Pen sample shows with expected codes. For these the
//! letters rest on Purple Pen's rule as its source states it, not on a sample: a loop inside a branch
//! other than the one the trunk arrives at, loops in sequence and a fork followed by a loop on the trunk.
//! (A loop at the start of the course is refused: [`super::Shape::LoopAtStart`].)

use super::{SplitKind, VariationCourse};

/// Most variations [`VariationCourse::codes`] lists.
pub const MAX_VARIATIONS_LISTED: usize = 5_000;

/// The letters of the branch starts in the order they are given.
const LETTERS: &[u8; 52] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Why a code cannot be resolved or the codes cannot be listed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CodeError {
    /// The course has no variation with this code. Codes compare case-sensitively. `code` is the string the
    /// caller passed, unchanged and of any length: a caller that shows it caps its length first.
    #[error("the course {course:?} has no variation {code:?}")]
    Unknown {
        /// The course's name.
        course: String,
        /// The code asked for.
        code: String,
    },
    /// The course has more variations than [`MAX_VARIATIONS_LISTED`].
    #[error("the course {course:?} has {count} variations, more than the {cap} that can be listed")]
    TooMany {
        /// The course's name.
        course: String,
        /// How many variations it has (saturated at `u64::MAX`).
        count: u64,
        /// [`MAX_VARIATIONS_LISTED`].
        cap: usize,
    },
    /// The variation has more stops than [`crate::model::MAX_STOPS_PER_COURSE`]. A course the reader
    /// accepts has at most that many course-controls and a route passes each once, so this guards the
    /// expansion rather than a case the reader lets through.
    #[error("the variation {code:?} of the course {course:?} has more than {cap} stops")]
    TooLong {
        /// The course's name.
        course: String,
        /// The code asked for.
        code: String,
        /// [`crate::model::MAX_STOPS_PER_COURSE`].
        cap: usize,
    },
}

impl VariationCourse {
    /// How many variations the course has, without listing them. Saturates at `u64::MAX`.
    pub fn count(&self) -> u64 {
        self.count_chain(Some(0), None)
    }

    /// The first `n` codes in letter order (`A` to `Z`, then `a` to `z`), at most
    /// [`MAX_VARIATIONS_LISTED`]. Only these are built, so this is quick on a course with very many
    /// variations. With at most 26 letters it is the start of [`Self::codes`].
    ///
    /// Past 26 letters the order differs from Purple Pen's, so this is a preview only. Anything that must
    /// match Purple Pen's order (the default variation, the listed codes when [`Self::count`] is at most
    /// [`MAX_VARIATIONS_LISTED`]) uses [`Self::codes`].
    pub fn first_codes(&self, n: usize) -> Vec<String> {
        let n = n.min(MAX_VARIATIONS_LISTED);
        let mut out = Vec::new();
        if n == 0 {
            return out;
        }
        let mut routes = Routes::new(self);
        routes.walk(Some(0), &mut String::new(), &mut |code| {
            out.push(code.to_string());
            out.len() < n
        });
        out
    }

    /// Every code, sorted as Purple Pen sorts them: letters compared without case
    /// (`OrdinalIgnoreCase`), ties broken by byte order. A course with more than
    /// [`MAX_VARIATIONS_LISTED`] variations is refused before any code is built.
    pub fn codes(&self) -> Result<Vec<String>, CodeError> {
        let count = self.count();
        if count > MAX_VARIATIONS_LISTED as u64 {
            return Err(CodeError::TooMany {
                course: self.name.clone(),
                count,
                cap: MAX_VARIATIONS_LISTED,
            });
        }
        let mut out = Vec::new();
        Routes::new(self).walk(Some(0), &mut String::new(), &mut |code| {
            out.push(code.to_string());
            true
        });
        out.sort_by(|a, b| {
            let a_upper = a.bytes().map(|c| c.to_ascii_uppercase());
            let b_upper = b.bytes().map(|c| c.to_ascii_uppercase());
            a_upper.cmp(b_upper).then_with(|| a.cmp(b))
        });
        Ok(out)
    }

    /// The variation path of `code`: the course-control ids of the members chosen at each fork and
    /// loop, in route order, each loop's exit included (Purple Pen's `VariationInfo.VariationPath`).
    /// The code is read in one walk; a letter the route cannot take there, a missing letter or a
    /// letter left over is [`CodeError::Unknown`]; that error echoes `code` as given, so a caller that shows
    /// it caps its length first.
    pub fn variation_path(&self, code: &str) -> Result<Vec<i64>, CodeError> {
        let unknown = || CodeError::Unknown {
            course: self.name.clone(),
            code: code.to_string(),
        };
        let mut routes = Routes::new(self);
        let mut letters = code.bytes();
        let mut path = Vec::new();
        let mut cur = Some(0);
        while let Some(n) = cur {
            let Some(g) = self.nodes[n].split else {
                cur = self.nodes[n].next;
                continue;
            };
            let options = routes.options(n, g);
            let m = match options.as_slice() {
                // The exit of a loop whose bodies are all run carries no letter.
                [only] if routes.letters[*only].is_none() => *only,
                _ => {
                    let want = letters.next().ok_or_else(unknown)?;
                    options
                        .into_iter()
                        .find(|&m| routes.letters[m] == Some(want))
                        .ok_or_else(unknown)?
                }
            };
            routes.run[m] = true;
            path.push(self.nodes[m].cc);
            cur = self.nodes[m].next;
        }
        if letters.next().is_some() {
            return Err(unknown());
        }
        Ok(path)
    }

    /// The number of ways from `start` to `stop` (exclusive) or the end of the course.
    fn count_chain(&self, start: Option<usize>, stop: Option<usize>) -> u64 {
        let mut total: u64 = 1;
        let mut cur = start;
        while let Some(n) = cur {
            if Some(n) == stop {
                break;
            }
            let Some(g) = self.nodes[n].split else {
                cur = self.nodes[n].next;
                continue;
            };
            let s = &self.splits[g];
            match s.kind {
                SplitKind::Fork => {
                    let ways = s.members.iter().fold(0u64, |sum, &m| {
                        sum.saturating_add(self.count_chain(self.nodes[m].next, Some(s.end)))
                    });
                    total = total.saturating_mul(ways);
                    cur = Some(s.end);
                }
                SplitKind::Loop => {
                    let bodies = &s.members[1..];
                    let orders = (1..=bodies.len() as u64).fold(1u64, u64::saturating_mul);
                    let ways = bodies.iter().fold(orders, |product, &m| {
                        product.saturating_mul(self.count_chain(self.nodes[m].next, Some(n)))
                    });
                    total = total.saturating_mul(ways);
                    cur = self.nodes[n].next;
                }
            }
        }
        total
    }

    /// The letter of each node that starts a branch, by node index.
    fn letters(&self) -> Vec<Option<u8>> {
        let mut out = vec![None; self.nodes.len()];
        let mut given = 0;
        self.letter_chain(Some(0), None, &mut given, &mut out);
        out
    }

    /// The combined walk from `start` to `stop` (exclusive), giving each group its letters on arrival.
    fn letter_chain(
        &self,
        start: Option<usize>,
        stop: Option<usize>,
        given: &mut usize,
        out: &mut [Option<u8>],
    ) {
        let mut cur = start;
        while let Some(n) = cur {
            if Some(n) == stop {
                return;
            }
            let Some(g) = self.nodes[n].split else {
                cur = self.nodes[n].next;
                continue;
            };
            let s = &self.splits[g];
            let starts = match s.kind {
                SplitKind::Fork => &s.members[..],
                SplitKind::Loop => &s.members[1..],
            };
            for &m in starts {
                if out[m].is_none() {
                    // The reader refuses a course with more branch starts than letters.
                    out[m] = LETTERS.get(*given).copied();
                    *given += 1;
                }
            }
            match s.kind {
                SplitKind::Fork => {
                    for &m in s.members.iter().filter(|&&m| m != n) {
                        self.letter_chain(self.nodes[m].next, Some(s.end), given, out);
                    }
                    self.letter_chain(self.nodes[n].next, Some(s.end), given, out);
                    cur = Some(s.end);
                }
                SplitKind::Loop => {
                    for &m in starts {
                        self.letter_chain(self.nodes[m].next, Some(n), given, out);
                    }
                    cur = self.nodes[n].next;
                }
            }
        }
    }
}

/// The routes through a course, walked as Purple Pen's `GetVariations` walks them: along `next` to the
/// end of the course, choosing at every split.
struct Routes<'a> {
    course: &'a VariationCourse,
    letters: Vec<Option<u8>>,
    /// The members chosen so far on the current route, by node index.
    run: Vec<bool>,
}

impl<'a> Routes<'a> {
    fn new(course: &'a VariationCourse) -> Self {
        Routes {
            course,
            letters: course.letters(),
            run: vec![false; course.nodes.len()],
        }
    }

    /// The members the route can take at node `n` of group `g`, in letter order: every member of a fork;
    /// the bodies of a loop not yet run, or its exit once all are.
    fn options(&self, n: usize, g: usize) -> Vec<usize> {
        let s = &self.course.splits[g];
        match s.kind {
            SplitKind::Fork => s.members.clone(),
            SplitKind::Loop => {
                let left: Vec<usize> = s.members[1..]
                    .iter()
                    .copied()
                    .filter(|&m| !self.run[m])
                    .collect();
                if left.is_empty() { vec![n] } else { left }
            }
        }
    }

    /// Walks every route from `cur` on, in letter order, and hands each finished code to `emit`; stops
    /// when `emit` returns false. Returns false when stopped.
    fn walk(
        &mut self,
        mut cur: Option<usize>,
        code: &mut String,
        emit: &mut dyn FnMut(&str) -> bool,
    ) -> bool {
        let course = self.course;
        let nodes = &course.nodes;
        loop {
            let Some(n) = cur else {
                return emit(code);
            };
            let Some(g) = nodes[n].split else {
                cur = nodes[n].next;
                continue;
            };
            for m in self.options(n, g) {
                let letter = self.letters[m];
                if let Some(l) = letter {
                    code.push(char::from(l));
                }
                self.run[m] = true;
                let go_on = self.walk(nodes[m].next, code, emit);
                self.run[m] = false;
                if letter.is_some() {
                    code.pop();
                }
                if !go_on {
                    return false;
                }
            }
            return true;
        }
    }
}
