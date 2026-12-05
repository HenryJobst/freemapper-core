# 0049. Course variations from the Purple Pen file

Date: 2026-12-05
Status: Accepted

## Context
A Purple Pen course can have forks and loops, used for relays and for mass-start events. A fork lets a runner
take one of several branches. A loop makes the runner run every branch in some order and come back to the exit
each time. One such course stands for many routes. `read_ppen` left these courses out and reported them with
`CourseNote::Variations`, so freemapper-print could not draw any of them. print (issue 22) draws one sheet per
chosen route, and the reader and the letters must therefore match Purple Pen exactly: a sheet named `ABC` that
shows the route Purple Pen calls `ABE` is worse than no sheet.

Purple Pen does not store the letters, the list of variations or the relay assignments in the `.ppen`. It
computes the letters from the file (`QueryEvent.GetVariantCodeMapping`) and writes the relay assignments only
into its IOF XML 3.0 export.

## Decision
- **Graph.** `read_ppen_with_variations` returns the plain event and, next to it, a `Variations` value with one
  `VariationCourse` per forked or looped course (the whole graph, Glossary: Variantenbahn) and one
  `RefusedCourse` with a `VariationError` per course it cannot walk. A refused course is left out alone. The
  other courses and the file read as before.
- **Letters.** The rule is Purple Pen's. Each branch start gets one letter per course, `A` to `Z`, then `a` to
  `z`. A loop's exit gets none. A combined walk follows the trunk. At a fork it walks the branches of every
  other member in list order, then the branch of the member the trunk arrives at, then continues at the join.
  At a loop it walks the bodies in list order and continues after the exit. A group takes its letters, in list
  order, when the walk first arrives at it. The code of a variation is the letters of its path, so exits add
  none. The name is `<course> <code>`. Codes compare case-sensitively. `codes()` sorts as Purple Pen does
  (ordinal, ignoring case, ties by bytes), so past 26 letters it differs from the letter order that
  `first_codes` gives; `first_codes` is a preview.
- **Count.** Splits in sequence multiply. A fork adds its branches. A loop of m bodies counts m! times the
  product of its bodies. The arithmetic saturates at `u64::MAX` and enumerates nothing.
- **Oracle.** Purple Pen's own source and tests at commit `bcd20c43c15a1f7746c68fa1ea9c881228ea5aee` are the
  test of the letters: `QueryEventTests.GetVariationString` (path `2,27,30,26,25,4,28` is `AEFDCI`),
  `GetAllVariations` (the 37 codes of sample Course 1, copied as data), `GetDesignatorsFromVariationChoices`
  and the nine relay baselines of `RelayVariationsTests` (`doublebranch`, `threeloop`, `twowayfork`,
  `loopwithbranches`, `nestedbranches`, `complexuneven`, `twowayfixed`, `fivewayfixed`, `fixedinnnerbranch`).
  The fixtures are `variations.ppen`, `relay.ppen`, `gaffle.ppen` and `relay/*.txt`. Their licence is the BSD
  3-clause text in the headers of `EventDB.cs`, `QueryEvent.cs` and `QueryEventTests.cs` ("Copyright (c)
  2006-2008, Peter Golde"), the same as for the other Purple Pen fixtures. `RelayVariations.cs` and
  `RelayVariationsTests.cs` have no header. The README next to the fixtures lists path, SHA-256, commit and
  licence per file. No file in the oracle carries the Microsoft Public License, which an earlier research note
  claimed.
  What is pinned, and what is not: the one path Purple Pen's tests state is `AEFDCI` of sample Course 1. The
  baselines (`relay/*.txt`) pin the set of codes of each course (the tests compare the distinct codes with
  `codes()`), not paths. The paths the tests give for `NestedBranch`, `Nested Fixed` and `ACDEFH` are what the rule
  gives for those codes; no Purple Pen file states them. `doublebranch_baseline.xml` holds only the team table
  (143 teams of 6 legs of `DoubleBranch`), not the course; the course is in `relay.ppen`.
- **Covered shapes.** A sample with expected codes shows each of these: a fork, a loop, forks in sequence, a
  fork inside each branch of a fork, a loop inside a fork branch, two forks in sequence inside one fork branch,
  forks in two bodies of one loop, one of them joining at the loop's exit, a fork at the start control, and a
  fork inside a loop body inside a fork branch. Three more are accepted on Purple Pen's rule alone, because its
  source states the letters and no sample shows them (rule-based, without a sample): a loop inside a branch
  other than the one the trunk arrives at, loops in sequence, and a fork followed by a loop on the trunk.
- **Refused shapes.** `VariationError::Unverified` names a shape no sample shows and the rule does not settle:
  a loop inside a loop body, two forks in one loop body, a fork or loop inside a fork inside a loop body,
  nesting deeper than the samples (a fork in a fork in a fork), a loop at the start of the course (its exit is
  the first course-control; no sample starts so, and the first stop of the combined walk is the one place where
  the rule and a sample could differ) and a loop at the end of the course (an exit without `next`; Purple Pen's
  `GetVariations` would drop the exit from the path). The shape is a public `Shape` value in the error;
  `VariationError` and `CodeError` are `#[non_exhaustive]`, and their messages name no course-control id (the
  ids stay in the fields). A refused shape is widened
  only with a real sample that shows its letters.
- **Structure errors.** Also refused, each with its own `VariationError`: an unknown `variation` value, a
  missing `variation-end` or member list, members that disagree, an undefined course-control or control, a
  branch that never reaches its join or loops inside itself, a course-control used twice, a score course with a
  split, and a split control without a location. A revisit inside one chain is `Unreachable`; a course-control
  reached by a second chain is `UsedTwice`.
- **Caps.** `MAX_BRANCH_LETTERS` 52 (the most branch starts a course has, one letter each; a loop of 52 bodies
  lists 53 entries and the reader keeps at most that many, so a 54th entry is `TooManyBranches`),
  `MAX_SPLIT_DEPTH` 16, `MAX_VARIATIONS_LISTED` 5,000 (`codes()` returns `CodeError::TooMany` before it
  enumerates; `first_codes(n)` caps `n` at this value), and the existing course limits (`MAX_STOPS_PER_COURSE` and the point and text budgets). The graph has
  its own point and text budget, so a limit refuses that one course (`VariationError::TooLarge`) and never the
  file. A loop of eight bodies counts 40,320 variations without listing them.
- **Expansion.** `VariationCourse::expand(code)` returns an ordinary `Course<RawPoint>` named `<course> <code>`
  with the course's name as family. Id, kind, climb, print scale hint, object ratio and secondary title are
  kept and the length is `None`. `share_specials` copies a course's special objects to its variations.
  `variation_path`, `controls()` and `variation_name` support the callers.
- **Team table.** `read_team_assignments` reads the `TeamCourseAssignment` rows of an IOF XML 3.0 export from
  Purple Pen into `TeamAssignments`: team (`BibNumber`, else `TeamName`), leg, whole `CourseName` and
  `CourseFamily`, in file order. It lives in core with the other course readers and shares their limits
  (ADR 0019). `CourseName` is `<family> <code>`. `codes_by_family` gives per family, in order of first
  appearance, the distinct codes in row order (not sorted), found by the `CourseFamily` prefix and a space, so a
  family with spaces in its name works. A leg without a family, or whose name does not start with the family,
  adds no code there, and it is not lost: `TeamAssignments::legs` is public, and print matches those rows
  against `<course> <code>` itself.
- **Print's budget.** `Course::points`, `Special::points` and `CourseEvent::points` give the points the output
  budget of a read counts, so that print can pay each expansion from it (`expand` copies bends and gaps). Every
  expansion keeps the base course's `id`; callers key variations by name. `RefusedCourse` has the `index` and
  `print_scale_hint` of the readable courses.
- **Additive.** No public type changes shape. `read_ppen` calls `read_ppen_with_variations` and gives the same
  courses and notes for every input except one: a `<variation-naming>` element at course level, which Purple
  Pen writes and the reader now knows and ignores, no longer gives an `UnknownElement` note. The patch writer
  (`write_ppen_patch`) still refuses variation courses.

## Not decided here: the "differs" flag
The spec asks for the controls where a variation differs from the others. That needs a reference variation and
a rule for which one it is, and print does not need it. It is deferred. `VariationCourse::controls()` gives the
codes of all stops in walk order for a later flag.

## Discrepancies found while building
- Sample Course 1 has 37 variations, not the 72 of the research note. The fork at course-control 9 joins at
  course-control 10, the join of the first fork, so the loop and the fork `H/I/J` lie inside branch `A`:
  3! x 2 x 3 + 1 = 37.
- The path `ACDEFH` is a code in the oracle's list, not a path in `QueryEventTests.cs`. The test pins the path
  the rule gives (`2,25,26,27,30,4,9`) and says so.
- The covered shapes are wider than the plan's list: `nestedbranches` and `gaffle` show a fork in a fork.
- Purple Pen's own relay file `doubleBranch_baseline.xml` is `doublebranch_baseline.xml` in lower case.
- The real start and finish codes of the hand-made fixtures are `STA1` and `FIN1`.
- The licence of the oracle files is BSD 3-clause, not the Microsoft Public License.

## Rulings made while building
- A course-control that two chains reach is `UsedTwice`. One that a chain reaches again is `Unreachable`.
- A list entry that is not a number gives `MissingBranches`. A loop with a single entry gives
  `MissingBranches`. An undefined course-control gives `Undefined`; an undefined control gives
  `Control { id }` with the control's id.
- A loop group must be entered at member 0, which equals `variation-end`. A fork's join must not be a member.
- Broken structure keeps its own error; `Unverified` is returned only after the structural walk succeeded.
  `TooDeep` therefore fires only beyond 16 levels of otherwise valid nesting (nesting of 2 is accepted, 16 is
  `Unverified`, 17 is `TooDeep`).
- `read_ppen` builds no graph, so its budget and its notes do not change. The graph pass has its own budget.
- `variation-naming` is a known child of the course element and is ignored.
- `first_codes` is capped at `MAX_VARIATIONS_LISTED`. In `codes()`, two codes that differ only in case sort
  upper case first (`A, a, B, b`), because Purple Pen's unstable sort leaves ties unspecified.
- `expand` drops the note about a partly flagged leg: a `Course` has no place for it.
  `CodeError::TooLong` guards the expansion and cannot occur through the reader.
- A team id is resolved when the team element ends. A leg whose `Leg` is not a number gets `None`, not an
  error. An empty or unclosed document is an XML error.

## Consequences
- Core takes a minor version step: new public API, additive, changelog entry. freemapper-courseplan has
  nothing to do.
- print can draw, count and name variations, and match a team table to them (print ADR 0086).
- A course in a shape no sample shows stays unreadable until someone supplies a sample.
