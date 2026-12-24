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
//! Letters and codes must match Purple Pen's exactly, and Purple Pen's own sample files with their expected
//! codes are the test. A course whose shape no sample shows is refused with
//! [`VariationError::Unverified`]: a loop inside a loop body, two forks in one loop body, a split inside a
//! fork inside a loop body, deeper nesting, and a loop at the start or at the end of the course. [`VariationCourse::count`],
//! [`VariationCourse::codes`] and [`VariationCourse::variation_path`] give the variations.
//!
//! Purple Pen's structure (`src/PurplePenCore/EventDB.cs`, `QueryEvent.cs`, commit
//! `bcd20c43c15a1f7746c68fa1ea9c881228ea5aee`): a split is a course-control with `variation`, `variation-end`,
//! a `next` and an ordered list of member course-controls (`<variation course-control="..."/>`). Every member
//! carries the same kind, end and list and has its own control and `next`.
//!
//! `variation-naming`, which Purple Pen writes at course level, is known and ignored.
//!
//! - Fork of n: n members, one of them the course-control the trunk arrives at. A branch is a member followed
//!   along `next` up to `variation-end` (exclusive), the join.
//! - Loop of m: m+1 members. Member 0 is the exit: it equals `variation-end` and the course-control the
//!   trunk arrives at. Member i (1..=m) followed along `next` comes back to the exit.

use std::collections::{HashMap, HashSet};

use crate::model::{
    CourseKind, Leg, LegFlagKind, LegFlagPart, MAX_STOPS_PER_COURSE, RawPoint, Stop,
};

mod expand;
mod walk;

pub use expand::{share_specials, variation_name};
pub use walk::{CodeError, MAX_VARIATIONS_LISTED};

/// Most branch starts in one course: one letter each, `A` to `Z` and `a` to `z`.
pub const MAX_BRANCH_LETTERS: usize = 52;
/// Deepest nesting of forks and loops.
pub const MAX_SPLIT_DEPTH: usize = 16;

/// Why a variation course cannot be walked. Each case refuses one course; the other courses of the file
/// read as before. `id` is a course-control id, or a control id for [`VariationError::Control`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum VariationError {
    /// The `variation` attribute of course-control `id` is neither `fork` nor `loop`.
    #[error("a course-control has the variation {value:?}, which is neither fork nor loop")]
    UnknownKind { id: i64, value: String },
    /// A split without `variation-end`.
    #[error("a fork or loop has no end")]
    MissingEnd { id: i64 },
    /// A split without a list of members, with an entry that is no number, or a loop with no body.
    #[error("a fork or loop has no usable list of branches")]
    MissingBranches { id: i64 },
    /// `<variation>` entries on a course-control that has no `variation` attribute.
    #[error("a course-control lists branches but is not a fork or loop")]
    BranchesWithoutVariation { id: i64 },
    /// A course-control that a link or list names but the file does not define (id 0: the course has none).
    #[error("the course uses a course-control that the file does not define")]
    Undefined { id: i64 },
    /// The members of a group disagree on kind, end or list, or the trunk arrives at the wrong member.
    #[error("the branches of a fork or loop disagree on kind, end or list")]
    Mismatch { id: i64 },
    /// A branch that never reaches the end of its group, or that runs in a circle.
    #[error("a branch never reaches the end of its fork or loop")]
    Unreachable { id: i64 },
    /// A course-control that two branches, or a branch and the trunk, both pass.
    #[error("a course-control is used twice")]
    UsedTwice { id: i64 },
    /// More branch starts than letters ([`MAX_BRANCH_LETTERS`]).
    #[error("the course has more than {MAX_BRANCH_LETTERS} branches")]
    TooManyBranches,
    /// Splits nested deeper than [`MAX_SPLIT_DEPTH`].
    #[error("forks and loops are nested deeper than {MAX_SPLIT_DEPTH} levels")]
    TooDeep,
    /// A structure whose letters no Purple Pen sample confirms; refused rather than guessed.
    #[error("{shape} is not verified against Purple Pen's letters")]
    Unverified {
        /// The shape.
        shape: Shape,
    },
    /// A score course with a split.
    #[error("a score course cannot have forks or loops")]
    Score,
    /// A control that is not defined or has no location; `id` is the control id.
    #[error("a control of the course is not defined or has no location")]
    Control { id: i64 },
    /// More course-controls than [`MAX_STOPS_PER_COURSE`].
    #[error("the course has more than {MAX_STOPS_PER_COURSE} stops")]
    TooManyStops,
    /// The course would exceed the point or text budget the variation courses of one file share.
    #[error("the course is too large to read together with the others")]
    TooLarge,
}

/// A shape of forks and loops that no Purple Pen sample shows with expected codes and whose letters the
/// source does not settle, so the reader refuses it ([`VariationError::Unverified`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// A loop inside the body of a loop.
    LoopInLoopBody,
    /// Two forks one after the other in one loop body.
    TwoForksInLoopBody,
    /// A fork or loop inside a fork inside a loop body.
    SplitInForkInLoopBody,
    /// Forks and loops nested deeper than in the samples.
    DeepNesting,
    /// A loop whose exit is the last course-control.
    LoopAtEnd,
    /// A loop whose exit is the first course-control.
    LoopAtStart,
}

impl Node {
    /// A course-control with Purple Pen's course-control id `cc` at the control `control_id`, followed by
    /// node `next` (an index into the nodes of the course). Whether it belongs to a fork or loop is not
    /// stated here: [`VariationCourse::from_graph`] takes that from the [`Split`] that lists it.
    pub fn new(cc: i64, control_id: i64, stop: Stop, next: Option<usize>) -> Node {
        Node {
            cc,
            control_id,
            stop,
            next,
            split: None,
        }
    }
}

impl Split {
    /// A fork or loop. `end` is the join of a fork or the exit of a loop, `members` the members in file
    /// order (a loop lists its exit first). All are indices into the nodes of the course.
    pub fn new(kind: SplitKind, end: usize, members: Vec<usize>) -> Split {
        Split { kind, end, members }
    }
}

impl VariationCourse {
    /// A course from a graph: `nodes` (node 0 is the first course-control) and `splits`. Everything else is
    /// empty, and `index` 0: set the position with [`VariationCourse::index`], the rest with the `with_*`
    /// methods.
    ///
    /// The graph goes through the walk the reader runs, so a course that was made here can be read back:
    /// every branch runs from its start to the join exactly once, no node is used twice, every node is
    /// reached, groups nest at most [`MAX_SPLIT_DEPTH`] deep, there are at most [`MAX_BRANCH_LETTERS`]
    /// branches, and a shape that no Purple Pen sample shows is refused ([`VariationError::Unverified`]).
    /// The course-control ids (`Node::cc`) must be unique; they are the ids the file holds and, for a new
    /// file, only names. The `split` field of a node is ignored: the splits say which nodes are members.
    /// The splits come back in the order of the walk, as the reader gives them.
    pub fn from_graph(
        name: impl Into<String>,
        nodes: Vec<Node>,
        splits: Vec<Split>,
    ) -> Result<VariationCourse, VariationError> {
        let (nodes, splits) = check_graph(nodes, splits)?;
        let ends = nodes.iter().map(|n| (n.control_id, LegEnd::NONE)).collect();
        Ok(VariationCourse {
            id: None,
            name: name.into(),
            index: 0,
            print_scale_hint: None,
            kind: CourseKind::Normal,
            climb_m: None,
            length_m: None,
            secondary_title: None,
            load: None,
            hide_from_reports: false,
            first_control_number: 1,
            score_column: crate::ScoreColumn::A,
            course_obj_ratio: None,
            nodes,
            splits,
            legs: HashMap::new(),
            ends,
        })
    }

    /// This course with another graph, checked as [`from_graph`](Self::from_graph) checks it. Name, position,
    /// course data and the legs stay; a leg whose controls the new graph no longer visits is dropped.
    pub fn with_graph(
        &self,
        nodes: Vec<Node>,
        splits: Vec<Split>,
    ) -> Result<VariationCourse, VariationError> {
        let (nodes, splits) = check_graph(nodes, splits)?;
        let used: HashSet<i64> = nodes.iter().map(|n| n.control_id).collect();
        let mut ends: HashMap<i64, LegEnd> =
            nodes.iter().map(|n| (n.control_id, LegEnd::NONE)).collect();
        for (id, end) in &self.ends {
            if let Some(e) = ends.get_mut(id) {
                *e = *end;
            }
        }
        let legs = self
            .legs
            .iter()
            .filter(|((a, b), _)| used.contains(a) && used.contains(b))
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        Ok(VariationCourse {
            nodes,
            splits,
            legs,
            ends,
            ..self.clone()
        })
    }

    /// The leg between two controls of the course (Purple Pen's ids, as [`Node::control_id`]), if the file
    /// or the caller gave it data.
    pub fn leg(&self, from: i64, to: i64) -> Option<&LegSpec> {
        self.legs.get(&(from, to))
    }

    /// The legs with data, by pair of control ids, in no particular order.
    pub fn legs(&self) -> impl Iterator<Item = ((i64, i64), &LegSpec)> {
        self.legs.iter().map(|(k, v)| (*k, v))
    }

    /// Sets the leg from control `from` to control `to`, both visited by the graph. A leg between other
    /// controls is refused with [`VariationError::Control`] naming `from`.
    pub fn with_leg(
        mut self,
        from: i64,
        to: i64,
        leg: LegSpec,
    ) -> Result<VariationCourse, VariationError> {
        for id in [from, to] {
            if !self.nodes.iter().any(|n| n.control_id == id) {
                return Err(VariationError::Control { id });
            }
        }
        self.legs.insert((from, to), leg);
        Ok(self)
    }

    /// Removes the leg data between two controls.
    #[must_use]
    pub fn without_leg(mut self, from: i64, to: i64) -> VariationCourse {
        self.legs.remove(&(from, to));
        self
    }

    /// The climb in metres.
    pub fn climb_m(&self) -> Option<f64> {
        self.climb_m
    }

    /// The length the course states (`course-length`), in metres.
    pub fn length_m(&self) -> Option<f64> {
        self.length_m
    }

    /// The second title line.
    pub fn secondary_title(&self) -> Option<&str> {
        self.secondary_title.as_deref()
    }

    /// The expected number of starters.
    pub fn load(&self) -> Option<u32> {
        self.load
    }

    /// Reports leave the course out.
    pub fn hide_from_reports(&self) -> bool {
        self.hide_from_reports
    }

    /// The number of the first control.
    pub fn first_control_number(&self) -> u32 {
        self.first_control_number
    }

    /// Sets the climb in metres.
    #[must_use]
    pub fn with_climb_m(mut self, climb_m: Option<f64>) -> VariationCourse {
        self.climb_m = climb_m;
        self
    }

    /// Sets the length the course states, in metres.
    #[must_use]
    pub fn with_length_m(mut self, length_m: Option<f64>) -> VariationCourse {
        self.length_m = length_m;
        self
    }

    /// Sets the second title line.
    #[must_use]
    pub fn with_secondary_title(mut self, title: Option<String>) -> VariationCourse {
        self.secondary_title = title;
        self
    }

    /// Sets the expected number of starters.
    #[must_use]
    pub fn with_load(mut self, load: Option<u32>) -> VariationCourse {
        self.load = load;
        self
    }

    /// Sets whether reports leave the course out.
    #[must_use]
    pub fn with_hide_from_reports(mut self, hide: bool) -> VariationCourse {
        self.hide_from_reports = hide;
        self
    }

    /// Sets the number of the first control (at least 1; the writer refuses 0).
    #[must_use]
    pub fn with_first_control_number(mut self, number: u32) -> VariationCourse {
        self.first_control_number = number;
        self
    }

    /// The course-controls; node 0 is the first one.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The forks and loops of the course, in the order the walk found them.
    pub fn splits(&self) -> &[Split] {
        &self.splits
    }
}

impl std::fmt::Display for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Shape::LoopInLoopBody => "a loop inside a loop body",
            Shape::TwoForksInLoopBody => "two forks in one loop body",
            Shape::SplitInForkInLoopBody => "a fork or loop inside a fork inside a loop body",
            Shape::DeepNesting => "forks and loops nested deeper than in Purple Pen's samples",
            Shape::LoopAtEnd => "a loop at the end of the course",
            Shape::LoopAtStart => "a loop at the start of the course",
        })
    }
}

/// The variation courses of one file, in course order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Variations {
    /// The courses the reader can walk.
    pub courses: Vec<VariationCourse>,
    /// The courses with forks or loops it cannot, with the reason.
    pub refused: Vec<RefusedCourse>,
}

/// A course with forks or loops that the reader cannot walk.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusedCourse {
    /// The course's name.
    pub name: String,
    /// The position in `RawEvent::courses` the course would have had.
    pub index: usize,
    /// The course's print scale, as for [`crate::Course::print_scale_hint`].
    pub print_scale_hint: Option<u32>,
    /// Why it cannot be walked.
    pub error: VariationError,
}

/// A variation course: a course with forks or loops, as the graph Purple Pen stores (a course variation is
/// one path through it).
#[derive(Debug, Clone, PartialEq)]
pub struct VariationCourse {
    /// Purple Pen's id of the course; `None` for an id outside `u32`.
    pub id: Option<u32>,
    /// The course's name.
    pub name: String,
    /// The position in `RawEvent::courses` the course would have had.
    pub index: usize,
    /// The course's print scale, as for [`crate::Course::print_scale_hint`].
    pub print_scale_hint: Option<u32>,
    pub(crate) kind: CourseKind,
    pub(crate) climb_m: Option<f64>,
    pub(crate) length_m: Option<f64>,
    pub(crate) secondary_title: Option<String>,
    pub(crate) load: Option<u32>,
    pub(crate) hide_from_reports: bool,
    pub(crate) first_control_number: u32,
    pub(crate) score_column: crate::ScoreColumn,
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
#[non_exhaustive]
pub enum SplitKind {
    /// The runners split up and meet again at the join.
    Fork,
    /// The runners run a loop body any number of times, then leave at the exit.
    Loop,
}

/// One course-control of a variation course.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Node {
    /// Purple Pen's course-control id.
    pub cc: i64,
    /// Purple Pen's control id.
    pub control_id: i64,
    /// The stop as the course shows it.
    pub stop: Stop,
    /// The next node along the course, as an index into [`VariationCourse::nodes`].
    pub next: Option<usize>,
    /// The group this node is a member of, as an index into the course's splits.
    pub split: Option<usize>,
}

/// A fork or loop: the members in file order and the join (fork) or the exit (loop).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Split {
    /// Fork or loop.
    pub kind: SplitKind,
    /// The join of a fork, the exit of a loop, as an index into [`VariationCourse::nodes`].
    pub end: usize,
    /// The members in file order, as indices into [`VariationCourse::nodes`].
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

/// The data of one `leg` element, as the file has it.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct LegSpec {
    /// The `kind` of the `flagging` child: `all`, `beginning-part`, `end-part`, `map-issue-middle`.
    pub flagging: Option<String>,
    /// `flagging/@x` and `@y`: where a partial flagging stops, starts or sits.
    pub flag_at: Option<RawPoint>,
    /// The bends, in map millimetres in the frame of the file.
    pub bends: Vec<RawPoint>,
    /// The gaps as start and end along the leg.
    pub gaps: Vec<(f64, f64)>,
}

impl LegSpec {
    /// A leg with `bends` and `gaps`, no flagging.
    pub fn new(bends: Vec<RawPoint>, gaps: Vec<(f64, f64)>) -> LegSpec {
        LegSpec {
            bends,
            gaps,
            ..LegSpec::default()
        }
    }

    /// The leg as a marked route (`flagging kind="all"`).
    #[must_use]
    pub fn marked(mut self) -> LegSpec {
        self.flagging = Some("all".into());
        self
    }
}

/// What decides whether Purple Pen flags a leg on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LegEnd {
    pub map_issue: bool,
    pub map_exchange: bool,
    /// A finish whose symbol is 14.1.
    pub finish_14_1: bool,
}

impl LegEnd {
    pub(crate) const NONE: LegEnd = LegEnd {
        map_issue: false,
        map_exchange: false,
        finish_14_1: false,
    };
}

/// The leg from a control `a` to a control `b`, and the flagging value to note when the file's flagging is one
/// the model cannot hold (an unknown kind, or a partial flagging without its point). `spec` is the leg element
/// of the file, if any.
pub(crate) fn make_leg(
    a: LegEnd,
    b: LegEnd,
    spec: Option<&LegSpec>,
) -> (Leg<RawPoint>, Option<String>) {
    let flagging = spec.and_then(|l| l.flagging.as_deref()).unwrap_or("none");
    let implied = a.map_issue || b.map_exchange || b.finish_14_1;
    let marked = implied || flagging == "all";
    let kind = match flagging {
        "beginning-part" => Some(LegFlagKind::Beginning),
        "end-part" => Some(LegFlagKind::End),
        "map-issue-middle" => Some(LegFlagKind::IssuePointMiddle),
        _ => None,
    };
    let at = spec.and_then(|l| l.flag_at);
    let flag_part = match (kind, at) {
        // The leg from a map issue point is a marked route, and its middle is where the point is drawn.
        (Some(kind), Some(at))
            if !marked || (a.map_issue && kind == LegFlagKind::IssuePointMiddle) =>
        {
            Some(LegFlagPart { kind, at })
        }
        _ => None,
    };
    let unknown =
        !matches!(flagging, "none" | "all") && (kind.is_none() || at.is_none()) && !marked;
    let leg = Leg {
        bends: spec.map(|l| l.bends.clone()).unwrap_or_default(),
        gaps: spec.map(|l| l.gaps.clone()).unwrap_or_default(),
        marked_route: marked,
        flag_part,
    };
    (leg, unknown.then(|| flagging.to_string()))
}

/// Checks the graph of `raw` (node 0 is the first course-control) and resolves ids to indices.
pub(crate) fn link(raw: Vec<RawNode>) -> Result<(Vec<Node>, Vec<Split>), VariationError> {
    link_with(raw, false)
}

/// [`link`]; with `strict`, a node the walk never reaches is an error (a graph handed in by a caller has
/// no reader that left such nodes out).
pub(crate) fn link_with(
    raw: Vec<RawNode>,
    strict: bool,
) -> Result<(Vec<Node>, Vec<Split>), VariationError> {
    // Node 0 is where the walk starts.
    if raw.is_empty() {
        return Err(VariationError::Undefined { id: 0 });
    }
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
        around: Vec::new(),
        unverified: None,
    };
    w.chain(Some(0), None, 0)?;
    if strict && let Some(n) = (0..w.nodes.len()).find(|n| !w.visited.contains(n)) {
        return Err(VariationError::Unreachable { id: w.cc(n) });
    }
    // Only a course that can be walked is checked against the samples.
    if let Some(shape) = w.unverified {
        return Err(VariationError::Unverified { shape });
    }
    Ok((w.nodes, w.splits))
}

/// A graph handed in by a caller, checked as the reader checks one it read. The nodes keep their order; the
/// splits come in the order of the walk.
fn check_graph(
    nodes: Vec<Node>,
    splits: Vec<Split>,
) -> Result<(Vec<Node>, Vec<Split>), VariationError> {
    let len = nodes.len();
    let mut seen = HashSet::new();
    for n in &nodes {
        if !seen.insert(n.cc) {
            return Err(VariationError::UsedTwice { id: n.cc });
        }
    }
    let ccs: Vec<i64> = nodes.iter().map(|n| n.cc).collect();
    let cc = |i: usize| ccs.get(i).copied();
    let mut shape: Vec<Option<RawSplit>> = Vec::new();
    shape.resize_with(len, || None);
    for sp in &splits {
        let least = if sp.kind == SplitKind::Loop { 2 } else { 1 };
        let first = sp.members.first().and_then(|&m| cc(m)).unwrap_or(0);
        if sp.members.len() < least {
            return Err(VariationError::MissingBranches { id: first });
        }
        let end = cc(sp.end).ok_or(VariationError::Undefined { id: 0 })?;
        let members = sp
            .members
            .iter()
            .map(|&m| cc(m).ok_or(VariationError::Undefined { id: 0 }))
            .collect::<Result<Vec<_>, _>>()?;
        for &m in &sp.members {
            if shape[m].is_some() {
                return Err(VariationError::Mismatch { id: ccs[m] });
            }
            shape[m] = Some(RawSplit {
                kind: sp.kind,
                end,
                members: members.clone(),
            });
        }
    }
    let mut raw = Vec::with_capacity(len);
    for (n, split) in nodes.into_iter().zip(shape) {
        let next = match n.next {
            None => None,
            Some(i) => Some(cc(i).ok_or(VariationError::Undefined { id: n.cc })?),
        };
        raw.push(RawNode {
            cc: n.cc,
            control_id: n.control_id,
            stop: n.stop,
            next,
            split,
        });
    }
    let (nodes, out) = link_with(raw, true)?;
    if out.len() != splits.len() {
        // A group the walk never met.
        return Err(VariationError::Unreachable { id: ccs[0] });
    }
    Ok((nodes, out))
}

/// The shapes Purple Pen's samples show with their expected codes (`variations.ppen`, `relay.ppen` and
/// `gaffle.ppen`, see `tests/fixtures/courses/ppen/README.md`): any split on the trunk; a fork or a loop
/// inside a fork branch; a fork inside a loop body, also when that loop lies in a fork branch. Splits in
/// sequence are shown on the trunk and inside a fork branch; a loop body holds at most one fork. `around`
/// are the kinds of the groups whose branches hold the new split, outermost first. Anything else returns
/// the shape that is not verified.
fn unverified_shape(around: &[SplitKind], kind: SplitKind) -> Option<Shape> {
    use SplitKind::{Fork, Loop};
    match (around, kind) {
        ([] | [Fork], _) | ([Loop] | [Fork, Loop], Fork) => None,
        (_, Loop) if around.contains(&Loop) => Some(Shape::LoopInLoopBody),
        ([.., Loop, Fork], _) => Some(Shape::SplitInForkInLoopBody),
        _ => Some(Shape::DeepNesting),
    }
}

struct Walker {
    nodes: Vec<Node>,
    shapes: Vec<Option<(SplitKind, usize, Vec<usize>)>>,
    splits: Vec<Split>,
    visited: HashSet<usize>,
    letters: usize,
    /// The kinds of the groups whose branch the walk is in, outermost first.
    around: Vec<SplitKind>,
    /// The first shape the walk found that no Purple Pen sample confirms.
    unverified: Option<Shape>,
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

    /// Records the first shape no sample confirms; the walk goes on so that a broken structure later in
    /// the course is still reported as such.
    fn unverified(&mut self, shape: Option<Shape>) {
        if self.unverified.is_none() {
            self.unverified = shape;
        }
    }

    /// Follows `next` from `start` until `stop` (exclusive) or, without a `stop`, the end of the course.
    /// A split on the way is walked and the chain goes on after its join. Returns the number of splits
    /// on the chain itself (not those inside their branches).
    fn chain(
        &mut self,
        start: Option<usize>,
        stop: Option<usize>,
        depth: usize,
    ) -> Result<usize, VariationError> {
        let mut local = HashSet::new();
        let mut cur = start;
        let mut last = None;
        let mut splits = 0;
        while let Some(n) = cur {
            if Some(n) == stop {
                return Ok(splits);
            }
            if !local.insert(n) {
                return Err(VariationError::Unreachable { id: self.cc(n) });
            }
            self.visit(n)?;
            last = Some(n);
            cur = if self.shapes[n].is_some() {
                splits += 1;
                self.split(n, depth)?
            } else {
                self.nodes[n].next
            };
        }
        match (stop, last) {
            (Some(_), Some(n)) => Err(VariationError::Unreachable { id: self.cc(n) }),
            _ => Ok(splits),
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
        self.unverified(unverified_shape(&self.around, kind));
        if kind == SplitKind::Loop && self.nodes[n].next.is_none() {
            self.unverified(Some(Shape::LoopAtEnd));
        }
        // Purple Pen's rule gives the letters, but no sample starts with a loop and the exit as first stop.
        if kind == SplitKind::Loop && self.around.is_empty() && n == 0 {
            self.unverified(Some(Shape::LoopAtStart));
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
        self.around.push(kind);
        for &m in bodies {
            if m != n {
                self.visit(m)?;
            }
            // The member is the branch's first stop; the branch goes on with its `next`.
            let rest = self.nodes[m].next;
            if rest.is_none() {
                return Err(VariationError::Unreachable { id: self.cc(m) });
            }
            let inner = self.chain(rest, Some(end), depth + 1)?;
            if kind == SplitKind::Loop && inner > 1 {
                self.unverified(Some(Shape::TwoForksInLoopBody));
            }
        }
        self.around.pop();
        Ok(match kind {
            SplitKind::Fork => Some(end),
            SplitKind::Loop => self.nodes[n].next,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_ppen_with_variations;

    fn course(file: &str) -> VariationCourse {
        let path = format!(
            "{}/tests/fixtures/courses/{file}",
            env!("CARGO_MANIFEST_DIR")
        );
        let (_, mut v) = read_ppen_with_variations(&std::fs::read(path).unwrap()).unwrap();
        assert!(v.refused.is_empty());
        v.courses.remove(0)
    }

    /// The course-control ids of `ids`, as indices into the nodes.
    fn ccs(c: &VariationCourse, ids: &[usize]) -> Vec<i64> {
        ids.iter().map(|&i| c.nodes[i].cc).collect()
    }

    #[test]
    fn the_fork_fixture_becomes_one_group_in_file_order() {
        let c = course("fork.ppen");
        assert_eq!(c.nodes[0].cc, 1);
        assert_eq!(c.nodes.len(), 7);
        assert_eq!(c.splits.len(), 1);
        let s = &c.splits[0];
        assert_eq!(s.kind, SplitKind::Fork);
        assert_eq!(c.nodes[s.end].cc, 7);
        assert_eq!(ccs(&c, &s.members), [2, 3]);
        // Both members use control 2 and still are two nodes.
        let members: Vec<_> = s.members.iter().map(|&m| &c.nodes[m]).collect();
        assert!(
            members
                .iter()
                .all(|n| n.control_id == 2 && n.split == Some(0))
        );
        assert_eq!(c.nodes.iter().filter(|n| n.split.is_some()).count(), 2);
        // The nodes keep their own `next`.
        let next: Vec<_> = members
            .iter()
            .map(|n| c.nodes[n.next.unwrap()].cc)
            .collect();
        assert_eq!(next, [4, 5]);
        assert_eq!(
            c.nodes[ccs_index(&c, 4)]
                .stop
                .number_text_at
                .map(|o| o.dx_mm),
            Some(1.0)
        );
    }

    fn ccs_index(c: &VariationCourse, cc: i64) -> usize {
        c.nodes.iter().position(|n| n.cc == cc).unwrap()
    }

    #[test]
    fn the_loop_fixture_becomes_one_group_with_the_exit_first() {
        let c = course("loop.ppen");
        assert_eq!(c.nodes.len(), 10);
        assert_eq!(c.splits.len(), 1);
        let s = &c.splits[0];
        assert_eq!(s.kind, SplitKind::Loop);
        assert_eq!(ccs(&c, &s.members), [3, 4, 5, 6]);
        assert_eq!(c.nodes[s.end].cc, 3);
        assert_eq!(s.members[0], s.end);
        // Each body leads back to the exit.
        for &m in &s.members[1..] {
            let body = c.nodes[m].next.unwrap();
            assert_eq!(c.nodes[body].next, Some(s.end));
        }
    }

    #[test]
    fn the_leg_table_holds_the_legs_between_controls_of_the_course() {
        let c = course("fork.ppen");
        assert!(c.legs.is_empty());
        assert_eq!(c.ends.len(), 6);
    }

    #[test]
    fn an_empty_node_list_is_an_error_not_a_panic() {
        assert_eq!(link(Vec::new()), Err(VariationError::Undefined { id: 0 }));
    }

    /// Every variation course of the fixtures that Purple Pen's samples and the tests hold.
    fn all_fixture_courses() -> Vec<VariationCourse> {
        let dir = env!("CARGO_MANIFEST_DIR");
        let files = [
            "fork.ppen",
            "loop.ppen",
            "ppen/variations.ppen",
            "ppen/relay.ppen",
            "ppen/gaffle.ppen",
            "pp-examples.ppen",
        ];
        let mut out = Vec::new();
        for f in files {
            let path = format!("{dir}/tests/fixtures/courses/{f}");
            let (_, v) = read_ppen_with_variations(&std::fs::read(path).unwrap()).unwrap();
            out.extend(v.courses);
        }
        assert!(out.len() >= 6, "the fixtures hold few variation courses");
        out
    }

    #[test]
    fn a_graph_read_from_a_fixture_is_accepted_again_unchanged() {
        for c in all_fixture_courses() {
            let again = VariationCourse::from_graph(
                c.name.clone(),
                c.nodes().to_vec(),
                c.splits().to_vec(),
            )
            .unwrap();
            assert_eq!(again.nodes(), c.nodes(), "{}", c.name);
            assert_eq!(again.splits(), c.splits(), "{}", c.name);
            let with = c
                .with_graph(c.nodes().to_vec(), c.splits().to_vec())
                .unwrap();
            assert_eq!(with, c, "{}", c.name);
        }
    }

    #[test]
    fn the_defaults_of_from_graph_are_empty() {
        let c = course("fork.ppen");
        let n = VariationCourse::from_graph("X", c.nodes().to_vec(), c.splits().to_vec()).unwrap();
        assert_eq!(n.name, "X");
        assert_eq!((n.id, n.index, n.print_scale_hint), (None, 0, None));
        assert_eq!((n.climb_m(), n.length_m(), n.load()), (None, None, None));
        assert_eq!(n.secondary_title(), None);
        assert!(!n.hide_from_reports());
        assert_eq!(n.first_control_number(), 1);
        assert_eq!(n.legs().count(), 0);
        // The other methods of the course still work on it.
        assert_eq!(n.count(), c.count());
        assert!(n.expand("A").is_ok());
    }

    fn pieces() -> (Vec<Node>, Vec<Split>) {
        let c = course("fork.ppen");
        (c.nodes().to_vec(), c.splits().to_vec())
    }

    #[test]
    fn a_graph_the_reader_would_refuse_is_refused_with_the_readers_error() {
        // Twice the same course-control id.
        let (mut nodes, splits) = pieces();
        nodes[1].cc = nodes[0].cc;
        assert!(matches!(
            VariationCourse::from_graph("X", nodes, splits),
            Err(VariationError::UsedTwice { .. })
        ));
        // A `next` that points out of the course.
        let (mut nodes, splits) = pieces();
        nodes[0].next = Some(99);
        assert!(matches!(
            VariationCourse::from_graph("X", nodes, splits),
            Err(VariationError::Undefined { .. })
        ));
        // A node used by the trunk and by a branch.
        let (mut nodes, splits) = pieces();
        let last = nodes.len() - 1;
        nodes[last].next = Some(0);
        assert!(VariationCourse::from_graph("X", nodes, splits).is_err());
        // No nodes.
        assert_eq!(
            VariationCourse::from_graph("X", Vec::new(), Vec::new()),
            Err(VariationError::Undefined { id: 0 })
        );
        // A node nobody reaches.
        let (mut nodes, splits) = pieces();
        let stop = nodes[0].stop.clone();
        nodes.push(Node::new(500, 9, stop, None));
        assert!(matches!(
            VariationCourse::from_graph("X", nodes, splits),
            Err(VariationError::Unreachable { id: 500 })
        ));
        // A group that no node lists.
        let (nodes, mut splits) = pieces();
        splits.push(Split::new(SplitKind::Fork, 0, vec![0]));
        assert!(VariationCourse::from_graph("X", nodes, splits).is_err());
    }

    #[test]
    fn a_shape_no_sample_shows_is_refused_as_unverified() {
        // A loop at the start: the exit is node 0, one body of one stop, then the rest of the course.
        let stop = course("fork.ppen").nodes()[0].stop.clone();
        let node = |cc, next| Node::new(cc, cc, stop.clone(), next);
        let nodes = vec![
            node(1, Some(3)),
            node(2, Some(2)),
            node(3, Some(0)),
            node(4, None),
        ];
        let splits = vec![Split::new(SplitKind::Loop, 0, vec![0, 1])];
        let r = VariationCourse::from_graph("X", nodes, splits);
        assert_eq!(
            r,
            Err(VariationError::Unverified {
                shape: Shape::LoopAtStart
            })
        );
    }

    #[test]
    fn with_graph_drops_the_legs_of_controls_that_are_gone() {
        let c = course("fork.ppen");
        let first = c.nodes()[0].control_id;
        let second = c.nodes()[1].control_id;
        let c = c
            .with_leg(first, second, LegSpec::new(Vec::new(), vec![(1.0, 2.0)]))
            .unwrap();
        assert!(c.leg(first, second).is_some());
        assert!(matches!(
            c.clone().with_leg(first, 999, LegSpec::default()),
            Err(VariationError::Control { id: 999 })
        ));
        let same = c
            .with_graph(c.nodes().to_vec(), c.splits().to_vec())
            .unwrap();
        assert!(same.leg(first, second).is_some());
        assert!(same.without_leg(first, second).leg(first, second).is_none());
    }
}
