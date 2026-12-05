// SPDX-License-Identifier: AGPL-3.0-or-later

//! Purple Pen courses with forks and loops (course variations).
//!
//! A course-control with `variation="fork"` or `"loop"` splits a course. The `.ppen` reader keeps the graph
//! of such a course as a [`VariationCourse`] next to the plain courses and checks that it can be walked:
//! every branch runs from its start to the join of its group exactly once, no course-control is used twice,
//! groups nest at most [`MAX_SPLIT_DEPTH`] deep and a course has at most [`MAX_BRANCH_LETTERS`] branches. A
//! course the reader cannot walk is a [`RefusedCourse`] with the reason; the other courses of the file read
//! as before.
//!
//! Purple Pen's structure (`src/PurplePenCore/EventDB.cs`, `QueryEvent.cs`, commit
//! `bcd20c43c15a1f7746c68fa1ea9c881228ea5aee`): a split is a course-control with `variation`, `variation-end`,
//! a `next` and an ordered list of member course-controls (`<variation course-control="..."/>`). Every member
//! carries the same kind, end and list and has its own control and `next`.
//!
//! - Fork of n: n members, one of them the course-control the trunk arrives at. A branch is a member followed
//!   along `next` up to `variation-end` (exclusive), the join.
//! - Loop of m: m+1 members. Member 0 is the exit: it equals `variation-end` and the course-control the
//!   trunk arrives at. Member i (1..=m) followed along `next` comes back to the exit.

use std::collections::{HashMap, HashSet};

use crate::model::{CourseKind, Leg, MAX_STOPS_PER_COURSE, RawPoint, Stop};

/// Most branch starts in one course: one letter each, `A` to `Z` and `a` to `z`.
pub const MAX_BRANCH_LETTERS: usize = 52;
/// Deepest nesting of forks and loops.
pub const MAX_SPLIT_DEPTH: usize = 16;

/// Why a variation course cannot be walked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VariationError {
    #[error("the variation of course-control {id} is {value:?}, not fork or loop")]
    UnknownKind { id: i64, value: String },
    #[error("course-control {id} has a variation but no variation-end")]
    MissingEnd { id: i64 },
    #[error("course-control {id} has a variation but no list of branches")]
    MissingBranches { id: i64 },
    #[error("course-control {id} lists branches but has no variation")]
    BranchesWithoutVariation { id: i64 },
    #[error("course-control {id} is used but not defined")]
    Undefined { id: i64 },
    #[error("the members of the group at course-control {id} disagree on kind, end or list")]
    Mismatch { id: i64 },
    #[error("a branch at course-control {id} never reaches the end of its group")]
    Unreachable { id: i64 },
    #[error("course-control {id} is used twice")]
    UsedTwice { id: i64 },
    #[error("the course has more than {MAX_BRANCH_LETTERS} branches")]
    TooManyBranches,
    #[error("forks and loops are nested deeper than {MAX_SPLIT_DEPTH} levels")]
    TooDeep,
    #[error("the structure {shape} is not verified against Purple Pen's letters")]
    Unverified { shape: &'static str },
    #[error("a score course cannot have forks or loops")]
    Score,
    #[error("control {id} is not defined or has no location")]
    Control { id: i64 },
    #[error("the course has more than {MAX_STOPS_PER_COURSE} stops")]
    TooManyStops,
}

/// The variation courses of one file, in course order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Variations {
    pub courses: Vec<VariationCourse>,
    pub refused: Vec<RefusedCourse>,
}

/// A course with forks or loops that the reader cannot walk.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusedCourse {
    pub name: String,
    pub error: VariationError,
}

/// A course with forks or loops, as the graph Purple Pen stores.
#[derive(Debug, Clone, PartialEq)]
pub struct VariationCourse {
    /// Purple Pen's id of the course; `None` for an id outside `u32`.
    pub id: Option<u32>,
    pub name: String,
    /// The position in `RawEvent::courses` the course would have had.
    pub index: usize,
    pub print_scale_hint: Option<u32>,
    pub(crate) kind: CourseKind,
    pub(crate) climb_m: Option<f64>,
    pub(crate) secondary_title: Option<String>,
    pub(crate) course_obj_ratio: Option<f64>,
    /// Node 0 is the first course-control of the course.
    pub(crate) nodes: Vec<Node>,
    pub(crate) splits: Vec<Split>,
    /// The legs of the file between two controls of this course, by control ids.
    pub(crate) legs: HashMap<(i64, i64), LegSpec>,
    /// What the leg rules need to know about each control of the course, by control id.
    pub(crate) ends: HashMap<i64, LegEnd>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SplitKind {
    Fork,
    Loop,
}

/// One course-control of a variation course.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    /// Purple Pen's course-control id.
    pub cc: i64,
    pub control_id: i64,
    pub stop: Stop,
    pub next: Option<usize>,
    /// The group this node is a member of, as an index into the course's splits.
    pub split: Option<usize>,
}

/// A fork or loop: the members in file order and the join (fork) or the exit (loop).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Split {
    pub kind: SplitKind,
    pub end: usize,
    pub members: Vec<usize>,
}

/// A course-control as the reader found it, before the graph is checked.
pub(crate) struct RawNode {
    pub cc: i64,
    pub control_id: i64,
    pub stop: Stop,
    pub next: Option<i64>,
    pub split: Option<RawSplit>,
}

pub(crate) struct RawSplit {
    pub kind: SplitKind,
    pub end: i64,
    pub members: Vec<i64>,
}

/// The data of one `leg` element.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LegSpec {
    pub flagging: Option<String>,
    pub bends: Vec<RawPoint>,
    pub gaps: Vec<(f64, f64)>,
}

/// What decides whether Purple Pen flags a leg on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LegEnd {
    pub map_issue: bool,
    pub map_exchange: bool,
    /// A finish whose symbol is 14.1.
    pub finish_14_1: bool,
}

/// The leg from a control `a` to a control `b`, and the flagging value to note when the leg is flagged only
/// partly (the overprint draws it as a normal leg). `spec` is the leg element of the file, if any.
pub(crate) fn make_leg(
    a: LegEnd,
    b: LegEnd,
    spec: Option<&LegSpec>,
) -> (Leg<RawPoint>, Option<String>) {
    let flagging = spec.and_then(|l| l.flagging.as_deref()).unwrap_or("none");
    let implied = a.map_issue || b.map_exchange || b.finish_14_1;
    let marked = implied || flagging == "all";
    let partly = (!marked && flagging != "none").then(|| flagging.to_string());
    let leg = Leg {
        bends: spec.map(|l| l.bends.clone()).unwrap_or_default(),
        gaps: spec.map(|l| l.gaps.clone()).unwrap_or_default(),
        marked_route: marked,
    };
    (leg, partly)
}

/// Checks the graph of `raw` (node 0 is the first course-control) and resolves ids to indices.
pub(crate) fn link(raw: Vec<RawNode>) -> Result<(Vec<Node>, Vec<Split>), VariationError> {
    let index: HashMap<i64, usize> = raw.iter().enumerate().map(|(i, n)| (n.cc, i)).collect();
    let find = |id: i64| {
        index
            .get(&id)
            .copied()
            .ok_or(VariationError::Undefined { id })
    };
    let mut nodes = Vec::with_capacity(raw.len());
    let mut shapes: Vec<Option<(SplitKind, usize, Vec<usize>)>> = Vec::with_capacity(raw.len());
    for n in raw {
        let shape = match &n.split {
            None => None,
            Some(s) => Some((
                s.kind,
                find(s.end)?,
                s.members
                    .iter()
                    .map(|m| find(*m))
                    .collect::<Result<Vec<_>, _>>()?,
            )),
        };
        shapes.push(shape);
        nodes.push(Node {
            cc: n.cc,
            control_id: n.control_id,
            stop: n.stop,
            next: n.next.map(find).transpose()?,
            split: None,
        });
    }
    let mut w = Walker {
        nodes,
        shapes,
        splits: Vec::new(),
        visited: HashSet::new(),
        letters: 0,
    };
    w.chain(Some(0), None, 0)?;
    Ok((w.nodes, w.splits))
}

struct Walker {
    nodes: Vec<Node>,
    shapes: Vec<Option<(SplitKind, usize, Vec<usize>)>>,
    splits: Vec<Split>,
    visited: HashSet<usize>,
    letters: usize,
}

impl Walker {
    fn cc(&self, n: usize) -> i64 {
        self.nodes[n].cc
    }

    /// Marks `n` as part of the course, once.
    fn visit(&mut self, n: usize) -> Result<(), VariationError> {
        if !self.visited.insert(n) {
            return Err(VariationError::UsedTwice { id: self.cc(n) });
        }
        if self.visited.len() > MAX_STOPS_PER_COURSE {
            return Err(VariationError::TooManyStops);
        }
        Ok(())
    }

    /// Follows `next` from `start` until `stop` (exclusive) or, without a `stop`, the end of the course.
    /// A split on the way is walked and the chain goes on after its join.
    fn chain(
        &mut self,
        start: Option<usize>,
        stop: Option<usize>,
        depth: usize,
    ) -> Result<(), VariationError> {
        let mut local = HashSet::new();
        let mut cur = start;
        let mut last = None;
        while let Some(n) = cur {
            if Some(n) == stop {
                return Ok(());
            }
            if !local.insert(n) {
                return Err(VariationError::Unreachable { id: self.cc(n) });
            }
            self.visit(n)?;
            last = Some(n);
            cur = if self.shapes[n].is_some() {
                self.split(n, depth)?
            } else {
                self.nodes[n].next
            };
        }
        match (stop, last) {
            (Some(_), Some(n)) => Err(VariationError::Unreachable { id: self.cc(n) }),
            _ => Ok(()),
        }
    }

    /// Walks the group `n` (already visited) arrives at; returns where the chain goes on.
    fn split(&mut self, n: usize, depth: usize) -> Result<Option<usize>, VariationError> {
        if depth >= MAX_SPLIT_DEPTH {
            return Err(VariationError::TooDeep);
        }
        let Some((kind, end, members)) = self.shapes[n].clone() else {
            return Ok(self.nodes[n].next);
        };
        let branches = match kind {
            SplitKind::Fork => members.len(),
            SplitKind::Loop => members.len().saturating_sub(1),
        };
        self.letters += branches;
        if branches > MAX_BRANCH_LETTERS || self.letters > MAX_BRANCH_LETTERS {
            return Err(VariationError::TooManyBranches);
        }
        // Every member says the same, and the trunk arrives at the right one.
        let mut distinct = HashSet::new();
        for &m in &members {
            let same = self.shapes[m]
                .as_ref()
                .is_some_and(|s| s.0 == kind && s.1 == end && s.2 == members);
            if !same || !distinct.insert(m) || self.nodes[m].split.is_some() {
                return Err(VariationError::Mismatch { id: self.cc(m) });
            }
        }
        let arrives_right = match kind {
            SplitKind::Fork => members.contains(&n) && !members.contains(&end),
            SplitKind::Loop => members.first() == Some(&n) && end == n,
        };
        if !arrives_right {
            return Err(VariationError::Mismatch { id: self.cc(n) });
        }
        let at = self.splits.len();
        self.splits.push(Split {
            kind,
            end,
            members: members.clone(),
        });
        for &m in &members {
            self.nodes[m].split = Some(at);
        }
        let bodies: &[usize] = match kind {
            SplitKind::Fork => &members,
            SplitKind::Loop => &members[1..],
        };
        for &m in bodies {
            if m != n {
                self.visit(m)?;
            }
            // The member is the branch's first stop; the branch goes on with its `next`.
            let rest = self.nodes[m].next;
            if rest.is_none() {
                return Err(VariationError::Unreachable { id: self.cc(m) });
            }
            self.chain(rest, Some(end), depth + 1)?;
        }
        Ok(match kind {
            SplitKind::Fork => Some(end),
            SplitKind::Loop => self.nodes[n].next,
        })
    }
}
