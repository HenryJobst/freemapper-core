# 0054. More special objects, the look of texts and lines, and white-out masks

Date: 2026-12-14
Status: Accepted

## Context
freemapper-courseplan (slice S3b of its Purple Pen parity roadmap) needs the special objects the reader only
noted as `UnknownElement` (registration mark, optional crossing point, temporary construction, image,
descriptions), a writer for texts with their font and box, the colour and width of lines, and a white-out that
hides the map. freemapper-print uses the same crates: its tests build `Special::Text` and `Special::Line` with
every field and call `Overprint::default()`, it masks white-outs itself (mask ids `whiteout-<n>`, chosen per
course by its assignment), and it shows the note `WhiteOutLaterInM4`. None of that may change *(user)*.

## Decision
- **Source.** Names and attributes are Purple Pen's, `EventDB.cs` at the commit the reader names: kinds
  `registration-mark`, `optional-crossing-point` (`orientation`, `stretch`), `temporary-construction`, `image`
  (`image-data/@format` and base64 text, two corners), `descriptions` (two corners, `appearance/@columns`), and
  `font`, `appearance` for text and line. `rectangle` and `ellipse` stay notes.
- **New variants.** `Special` gains `RegistrationMark`, `OptionalCrossing`, `TemporaryConstruction`, `Image`
  and `Descriptions`. `Special` is not `non_exhaustive`, so an exhaustive `match` in an app needs the five
  branches. `points`, `id`, `courses` and `map_points` cover them. The image keeps its data as base64 text so
  that a write gives the same bytes.
- **Look beside the variants.** `Special::Text` and `Special::Line` keep their fields. Font, bold, italic,
  auto size, box and colour of a text are `TextStyle`, the appearance of a line is `LineAppearance`
  (`LineKind`, `SpecialColor`). Both sit in `SpecialStyles`, keyed by the index in `specials`. Reading with
  `read_ppen_styled`, writing with `write_ppen_styled` and `write_ppen_patch_styled`. `read_ppen`,
  `write_ppen` and `write_ppen_patch` keep their signatures. An object without an entry gets Purple Pen's
  default when it is new (Arial, a box worked out from the text, a purple line of 0.35 mm) *(Claude's call)*,
  and a patch keeps what the file has for it.
- **Reader.** The five kinds are read; fewer than two locations for a text, image or descriptions special gives
  the note `special:<kind> without a box`. A text without font height is auto-sized: `size_mm` is the box height,
  as before. The note `WhiteOutLaterInM4` stays, because print shows it.
- **Writer.** A text writes `text`, `font`, an optional `appearance` and two locations (corner and corner plus
  box, y up). Without a box it is worked out as 0.55 times the font height per character of the longest line
  and 1.2 times the font height per line *(Claude's call, an estimate)*. Image data that is not base64, a
  construction with several rings and a CMYK value outside 0 to 1 are refused.
- **Patch.** Each part is compared as `f32` with what the reader makes of the base: points, text, font,
  appearance or colour, box, orientation and stretch, image, columns. Only a differing part is rewritten.
  Without a box in the style, the box of the file stays unless text, size or font change.
- **White-out mask.** `freemapper_render::overprint::white_out_clips(course, event, to_page, frame)` returns
  one `MapClip` per ring of every white-out that applies to the course, at most `MAX_WHITE_OUTS` (256, then
  `cut`). One clip per ring, because two overlapping outlines in one clip cancel where they cross. The caller
  appends them to `RenderedPage::map_clips`. The backends already apply `map_clips` to the map primitives only,
  in the one clip block before and after the lower purple, so the layer order and the nesting depth are those
  of a page without white-outs (a test in `pdf.rs` pins it). `overprint` still draws nothing for a white-out,
  and `Overprint` and `RenderedPage` get no field.
- **Why not in `overprint`.** Print builds its own mask for each white-out, and an assignment can replace one by
  a mask of its own. A mask from `overprint` would hide the area a second time. The two stay apart: print does
  not call `white_out_clips`, an app without such an assignment does.
- **Not done.** The renderer draws none of the five new kinds and ignores the look of lines and texts. Partial
  flags (`flag_part`) are not drawn.

## Consequences
- Apps that match `Special` exhaustively add five branches. Nothing else breaks: freemapper-print's workspace
  compiles and passes its tests unchanged against this branch.
- `read_ppen` now returns the descriptions special and no note `special:descriptions ignored (layout decides)`.
  `FittedEvent::specials` therefore holds it; print's code ignores variants it does not know.
- A patch with an event that carries `Special::Text` no longer fails with `Unsupported`.
