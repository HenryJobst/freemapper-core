# 0067. Cutting a course into its parts

Date: 2026-12-27
Status: Accepted, extends ADR 0049

## Context
Purple Pen prints a course with map exchanges as one sheet per part. The model knew the exchange (`Stop::kind`,
`Stop::map_flip`) and drew the course on one page only, so a runner saw the second part at the start. freemapper-print
wants a sheet for each part (its issue #35).

A part is almost a course. It also has to know the number of its first control, the length and climb of the whole
course, and whether it shows the finish. Three things are drawn differently from an ordinary course: an exchange that
ends the part, the leg to it, and that finish.

Alternatives:
- Hand a range of stops to every drawing step. Overprint, numbers, description, masks, checks and centring would each
  need the range, and a step that ignores it shows a later part.
- Leave the split to the person, as separate courses in Purple Pen. The control numbers then start again and the
  lengths are wrong.

## Decision

### Cutting
- `course_parts(course, controls, show_finish)` returns ordinary `Course` values in running order. The new field
  `Course::part` holds a `CoursePart`: name of the whole course, number from 1, number of parts, index of the first
  stop, number of numbered controls in the whole course, how the part ends, and the finish to show. It is `None` for a
  whole course, and no reader sets it.
- A course is cut at each stop that is a map exchange, at a control or at a point of its own. A map flip cuts in the
  same way and sets `ends_with_flip`. The stop is in both parts. An exchange at the first or last stop cuts nothing, a
  score course is never cut, and a course without a cut gives an empty list.
- A part is named `<course>-<n>`. Id, length, climb and the other course data are those of the whole course.
  `first_control_number` counts on, so an exchange at a control has the same number on both parts.
- The caller picks the variation first (ADR 0049) and cuts the expanded course.

### Special objects
- Special objects name their courses by plain name, and a file can have a course called `X-2` beside the parts of `X`.
  `Course::filter_name` therefore gives a part the name `X`, U+001F, `2`, and a whole course its own name.
  `share_part_specials` adds this name to the objects of the course, except where the file limits an object to other
  parts. The overprint filters by `filter_name`; callers of `applies` and `white_out_clips` pass it too.
- This does not guarantee distinct names. Valid XML 1.0 cannot contain U+001F, but the reader accepts `&#31;`, so a
  crafted file can name a course like a part. The two then share a special object, and nothing else happens.

### Reading
- `read_ppen_parts` reads `part-options/@show-finish` and the `part` of a special object's course list in a pass of its
  own and returns `PartData`. The results of the other readers do not change. Purple Pen counts parts from 0 in the
  file, `PartData` from 1. A `part` that is not a number from 0 on is ignored.
  When a course repeats the options of a part, the last ones count (`EventDB.cs:1465-1470`, same commit as below).
- `PartData` names special objects by their index in `RawEvent::specials` of the same file, because not every object has
  an id.

### Limits
Each part is a copy, and a course of 500 stops can have 499 parts. The crate sets no limit on parts; it gives the caller
what it needs to set one.
- `part_count` counts the parts without copying anything.
- `Course::points` includes the circle gaps of the shown finish, so the caller can charge every part to
  `MAX_TOTAL_POINTS`.
- `share_part_specials` takes the length of each added name plus the size of a `String` from a budget the caller passes
  in and returns `CourseError::Limit` when it is used up. Without the fixed share, a course with a one-letter name could
  add millions of names. The caller starts with `MAX_TOTAL_TEXT_BYTES` for all parts of a file.

### Drawing
The rules are Purple Pen's, from `src/PurplePenCore/` at commit `ea4b5137a25c70a5f7fa220cc971003e479003d8`.
- An exchange at a control that ends a part is a plain control circle. The triangle is drawn only where the next part
  begins (`CourseView.cs:862-864`, `CourseFormatter.cs:688-696`).
- An exchange point of its own that ends a part is not drawn (`CourseView.cs:857-859`). The leg runs to the point
  itself, because a hidden control has the leg radius 0 (`CourseFormatter.cs:758-759` and `954-956`). The code treats
  the point as the end of a marked route, which already behaves like this.
- The finish in `CoursePart::finish` is drawn as its two circles with their gaps, without leg and number
  (`CourseView.cs:881-886`, `CourseFormatter.cs:158-161`). The last part never has one, because its finish is a stop.
- Purple Pen places automatic numbers after that finish, so they avoid it (`CourseFormatter.cs:163-184`).
  `stop_symbols` returns it last with the index `stops.len()`. It is no stop of the part, so a caller that looks up the
  stop of an obstacle has to handle this index.

### Orientation of front and back
`BuildReport::orientation_overflow` holds the overflow in portrait and in landscape, each as area and as summed length,
also when the orientation is fixed. `Orientation::Auto` decides by the same numbers. An app adds them up over the front
and the back of a sheet to turn both the same way.

## Consequences
- `Course` and `BuildReport` have a new public field. Code that writes these structs out in full adds `part: None` or
  `orientation_overflow: None`.
- Whole courses are drawn as before. An exchange at the last stop of a whole course keeps its triangle.
- Purple Pen counts a part for every exchange, also at the first or last stop (`QueryEvent.cs:507-514`). In a course
  that begins with an exchange, the `part` values in the file are therefore one higher than the parts cut here, and its
  part options and limited special objects go to the wrong part.
- Purple Pen leaves out the triangle at an exchange control for the map standard "2000" (`CourseFormatter.cs:690`). The
  overprint always draws it, as before.

Source: freemapper-print issue #35; design approved by the user on 2026-12-27.
