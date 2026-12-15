# 0057. The course overprint draws a leg flagged in part

Date: 2026-12-15
Status: Accepted

## Context
Purple Pen can flag only the beginning or the end of a leg (`flagging` of kind `beginning-part` or `end-part`,
up to or from one of the leg's bends). The model has carried this as `Leg::flag_part` since ADR 0050, but the
course overprint drew every leg as one solid line unless the whole leg was a marked route. A partly flagged leg
therefore printed as unflagged. freemapper-print owns the render crate and asked for it; the order of print's
gaps was decided by the user: first control number, then `flag_part`, then score courses.

## Decision
- **Drawing.** In `overprint`, a leg whose `flag_part` is `Beginning` is dashed in the upper purple (as a marked
  route, same dash and gap) from the circle of its first stop to the bend `at`, and a solid line in the lower
  purple after it. `End` is the reverse. The split is the path length to that bend on the page, so gaps (`gaps`)
  and the leg's bends keep working on both sides.
- **Edge cases.** A bend inside a circle puts the whole drawn leg on one side of the split. A point that matches no
  bend of the leg leaves the leg a plain line. `marked_route` wins over `flag_part`, as the model says.
- **Not drawn here.** `IssuePointMiddle` (the map issue point in the middle of a leg) is not drawn and leaves the
  leg a line. The symbol is a separate step.
- **`leg_lines`** (the lines other code measures against) is unchanged: a partly flagged leg stays one line there.

## Consequences
Sheets of courses with partly flagged legs change: the flagged part turns dashed. No API change, so no new
version beyond the next core release. Tests cover Beginning, End, a point that is no bend, and the map issue
point.
