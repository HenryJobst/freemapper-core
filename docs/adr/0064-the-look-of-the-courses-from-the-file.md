# 0064. The look of the courses from the course file

Date: 2026-12-24
Status: Accepted, extends ADR 0060 and 0063

## Context
The reader keeps the appearance settings of a `.ppen` in `PpenExtras` (ADR 0060). freemapper-print wants to draw them
(issue #32). Most are factors on sizes an app hands over in `CourseSymbolSizes` or the course colour, so the app can
apply them itself. Bold and outlined numbers, the dot in a control circle and the two symbols of fixed size, the bar of
a map issue point and the crosses of a forbidden route, are out of its reach.

## Decision
- `CourseLook` holds these four things and the factor for the lines of the registration mark. It is `non_exhaustive`. `overprint_with_course_look`, `stop_symbols_with_look` and
  `number_size_styled` take it. The functions without it keep their signatures and draw what they drew before.
- The renderer takes the values as they are. The app sets the limits and decides which settings of the file apply.
- Shapes follow Purple Pen (`CourseObject.cs`, `SymDef.cs` at 201417f). The dot is upper purple, in every control circle
  and not at start or finish. The outline has its width on each side of the digits, so the stroke is twice as wide,
  and the inside of the digits is white too. Both grow with the course factor.
- The outline is painted through `Overprint::own`, over the map and without Multiply, since Multiply cannot paint
  white. The number itself stays in the upper layer.
- `circle_ratio` makes the crosses of a forbidden route larger, with their lines. Their distance stays, and wider
  course lines do not change them.
- `read_ppen_with_appearance` reads the settings and no other extra. `read_ppen_full` refuses a file for a punch
  pattern or a text that has nothing to do with the look. A bad setting comes back as an error beside the event.

## Consequences
- An outline covers the lower purple under it, as in Purple Pen, but no upper purple. A number over a hatch shows the
  hatch through its outline.
- An outline covers a black or coloured special object under it.

Source: freemapper-print issue #32; design approved by the user on 2026-12-24.
