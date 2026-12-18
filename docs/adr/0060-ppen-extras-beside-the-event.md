# 0060. Event settings, punch data and texts of a .ppen in PpenExtras

Date: 2026-12-18
Status: Accepted

## Context
freemapper-courseplan keeps more of a Purple Pen event than the model holds: the course appearance, the
description language and colour, the punch card, custom symbol texts, the punch pattern of a control, free texts
on controls and stops, and the map issue point. A sync that drops them loses the person's work in Purple Pen.
Fields on `RawEvent`, `Control` and `Stop` would break every struct literal in print and courseplan *(user: no
existing signature or field changes)*.

## Decision
- **Side structure.** `PpenExtras` sits beside the event, as `SpecialStyles` does (ADR 0054). It holds
  `EventExtras` (description standard and language, `Appearance`, `PunchCard`, custom symbol texts), a map from
  the index of a control to `ControlExtras` (punch pattern, description text, a text line before and after, map
  issue place) and a map from `(course, stop)` to `StopExtras` (the two text lines).
- **Reader.** `read_ppen_full` returns the event, the styles and the extras. `read_ppen` and `read_ppen_styled`
  read as before and capture nothing extra. A punch pattern with fewer than size squared digits, or a size
  outside 1 to 32, is an error. Texts count against the reader's text budget and are refused above 10,000 characters
  each; at most 4,096 symbol texts.
- **Scratch writer.** `write_ppen_full` writes the settings in Purple Pen's order. `None` writes what the writer
  always wrote. The standard and language in the extras replace those of `ScratchOptions`. `scale_sizes` is the
  item scaling the circle gaps are keyed by, and `scale-sizes-circle-gaps="true"` goes with it.
- **Patch.** `write_ppen_patch_full` merges each `Some` setting into the element of the file and keeps
  attributes and children it does not know. A symbol text is replaced only when it differs, matched by its
  symbol. A control or stop with an entry gets exactly that entry; one without keeps the file's. A new item
  scaling rewrites the circle gaps of the event's courses under the new key and is refused when a course the
  event leaves out would lose its gaps.
- **Map issue point.** A start control with `map_issue: Some(place)` is written as `kind="map-issue"` with
  `map-issue-location` and the symbol 13.6, and the leg from it counts as flagged. A patch turns a start into one
  or moves its place; it does not turn one back. Any other kind is refused.
- **Compatibility.** With empty extras, `write_ppen_full` and `write_ppen_patch_full` give the bytes of the
  `_styled` functions, which now call them. `purple_pen_strict.rs` checks the new output.
- **Fixture.** `extras.ppen` is built by hand from the attribute audit and `sampleevent8.ppen`; it has not been
  opened in Purple Pen.

## Consequences
An app that wants the extras reads and writes through the `_full` functions and keeps the map. An app that
ignores them keeps today's behaviour, and a patch leaves the settings of the file untouched.

Source: freemapper-courseplan plan `2026-12-16-m3-p4-core-release`, tasks A3 to A6.
