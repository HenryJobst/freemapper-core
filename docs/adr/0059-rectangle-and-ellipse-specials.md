# 0059. Rectangle and ellipse special objects

Date: 2026-12-18
Status: Accepted

## Context
freemapper-courseplan (milestone M3, plan P4) takes over the two special objects of Purple Pen that ADR 0054 left
as notes: `rectangle` and `ellipse`. Both have two corners and the look of a line. The change must not alter any
existing signature, field or variant, and print's tests build `Special` values of the old kinds.

## Decision
- **Variants.** `Special` gains `Rectangle { id, from, to, corner_radius_mm, courses }` and
  `Ellipse { id, from, to, courses }`. `Special` is not `non_exhaustive`, so an exhaustive `match` in an app needs
  two more arms. `points`, `id`, `courses`, `courses_mut` and `map_points` cover them.
- **Look.** Both take the look of a line from `SpecialStyles.lines`, keyed by the index in `specials`
  (`LineAppearance`, ADR 0054). The corner radius is the `corner-radius` attribute of `appearance`; the model
  keeps it on the variant, since a line has none. A negative or non-finite radius is refused when writing, a
  negative one in a file reads as 0.
- **Reader.** A rectangle or ellipse with fewer than two locations gives the note `special:rectangle without a
  box` (`special:ellipse ...`). The note `special:rectangle` and `special:ellipse` for unknown kinds is gone.
- **Writer and patch.** The scratch writer writes the two corners and, without a look, Purple Pen's default
  (single, purple, 0.35 mm). `corner-radius` is written for a rectangle only when it is above 0. The patch
  compares corners, look and radius as `f32` and rewrites only the part that differs.
- **Drawing.** `freemapper_render::overprint` draws both as closed lines in the layer of `Special::Line`, the
  lower one, with the width of `s.line`, for the courses the object belongs to. The ellipse is a polygon of 72
  points that touches the box on all four sides. Colour, dash and corner radius are not drawn yet; the corners of
  a rectangle stay square.

## Consequences
An exhaustive `match` on `Special` breaks once in each app. Files without the two kinds read and write as before.
A rectangle with rounded corners prints with square ones until a later change draws the radius.

Source: freemapper-courseplan plan `2026-12-16-m3-p4-core-release`, tasks A1 and A2.
