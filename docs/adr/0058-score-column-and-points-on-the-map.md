# 0058. The score column of a score course and the points on the map

Date: 2026-12-15
Status: Accepted

## Context
Purple Pen shows the points of a score course in a description column that the course picks
(`options/@score-column`: `A`, `B`, `H` or `none`; column A when the attribute is missing or unknown). In
`DescriptionFormatter.GetRegularLine` it puts the points as text into that box of each normal control with
`points > 0`, in place of what the box held: column B replaces the code, column H the extra text. The core read
`Stop::points` since v0.44.0 (ADR 0056) but dropped the column, so a printed description could not follow the
course. freemapper-print also wants the points behind the control code on the map (`33-5` or `33(5)`), as a layout
option, and freemapper-courseplan will export the column *(agreed with both)*. The user chose to follow Purple
Pen's column over a fixed one.

## Decision
- **Model.** `Course` gets `score_column: ScoreColumn` (`A`, `B`, `H`, `None`; `A` is the default). It matters for a
  score course only; a normal course keeps `A`. `Course` and `CourseKind` get `Default` (an empty normal course
  that counts from 1), so that a field added later does not break `Course { ..Default::default() }` literals; a
  literal that names every field names the new one too.
- **Reader.** `options/@score-column` is read for score courses, case-insensitively and trimmed; any other value
  is `A`, as `ReadScoreColumnAttribute` says. No note.
- **Writer and patch.** The attribute is written for a score course only when it is not `A`, so files without it stay
  byte-identical. The patch adds, changes and removes it to match the model.
- **Map text.** `freemapper_render::overprint::ScoreLabelStyle` (`Code`, `CodeDashPoints`, `CodeParenthesesPoints`)
  with `labels_styled` and `overprint_styled`; `labels` and `overprint` keep their signature and use `Code`. A score
  control with `points > 0` reads `33-5` or `33(5)`; one without keeps its code; a normal course ignores the style.
  The numbers given to the overprint still match by control code, and the app measures the longer text itself.

## Consequences
Struct literals of `Course` break once (print's tests, courseplan's model); `..Default::default()` ends that.
Sheets and files that use neither the column nor the style do not change.
