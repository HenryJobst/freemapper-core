# 0063. Special objects with the look of the course file

Date: 2026-12-23
Status: Accepted, extends ADR 0054 and 0059

## Context
The reader keeps the look of texts, lines, rectangles and ellipses and five kinds of special objects that the course
overprint did not draw (ADR 0054). A black text came out purple, a double line single, and a registration mark was
missing from the sheet (freemapper-print issue #31). freemapper-courseplan calls `overprint` for its preview and leaves
the five kinds out itself, so the plain drawing must not change.

## Decision
- **Entry.** `overprint_with_looks` takes an optional `SpecialLooks`: the reader's `SpecialStyles` and the decoded
  images, both keyed by the index in `FittedEvent::specials`. `overprint` and `overprint_styled` keep their signatures
  and draw what they drew before. The renderer decodes no image; an image without an entry is not drawn.
- **Sizes and shapes** are Purple Pen's (`CourseObject.cs`). The look of a line and the size of a text are map mm and
  scale with the geometry. The registration mark (4 mm, line 0.1 mm), the optional crossing point and the border of a
  temporary construction (0.1 mm) scale with the course symbols. The optional crossing point is the sign of a crossing
  point with a straight stretch in its middle. A construction is filled with half the course colour.
- **Text.** `size_mm` is the height of a digit, so the font size is that height divided by the digit height of the face.
  The plain drawing takes it as the font size and sets the text about 28 % smaller; it stays as it is. An auto-sized
  text gets the largest size that fits its box. The font is Arimo in every case; an app can tell with
  `fonts::substituted`.
- **Paint order** follows `CourseLayout.cs`: map, images, own colours, black, purple. `Overprint::own` holds the first
  three as `SheetItem`s, painted without Multiply. `Overprint::tinted` holds shapes in a share of the course colour,
  painted with Multiply. Lower purple keeps its place among the map colours.
- **Descriptions** are not drawn. The box is the app's business.

## Consequences
- `Overprint` has two new fields. A struct literal that names every field needs `..Overprint::default()`; none of the
  apps has one.
- Corners of a line stay round and those of a box pointed, where Purple Pen bevels a line. The difference is smaller
  than the line width.
- Purple Pen fits the dashes of a line to its corners and its end. Here the last dash is cut where the line ends.

Source: freemapper-print issue #31; design approved by the user on 2026-12-23.
