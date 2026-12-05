# 0050. Course data and leg flagging from the Purple Pen file

Date: 2026-12-05
Status: Accepted

## Context
freemapper-courseplan wants to round-trip Purple Pen courses without loss (its slice S4). The core model had the
secondary title, the length override and the print scale, but dropped four more things that a Purple Pen course
and its legs carry: the competitor load, the "hide from reports" flag, the number of the first control, and
flagging of a leg in part. The reader noted the first control number and partial flagging as unknown, and the
writer left a partial flagging in the base file alone only by accident of the patch path.

## Decision
- **Source.** The attribute names are Purple Pen's own, `EventDB.cs` at commit
  `201417f97bb69302e3e0db123f428870e0914515`: `Course.ReadAttributesAndContent` (`options/@load`,
  `options/@hide-from-reports`, `options/@course-length`, `first/@control-number`) and `Leg.ReadAttributesAndContent`
  (`flagging/@kind` with `none`, `all`, `beginning-part`, `end-part`, `map-issue-middle`, and `@x`, `@y` for the
  three partial kinds). Nothing is invented. A file of that commit with each of them is the hand-built fixture
  `course-data.ppen`.
- **Model.** `Course` gets `load: Option<u32>` (none when the file has none or a negative one, as Purple Pen's
  `-1`), `hide_from_reports: bool` (default false) and `first_control_number: u32` (default 1). The length
  override stays `length_m`, which the reader already filled from `options/@course-length`. `Leg` gets
  `flag_part: Option<LegFlagPart<P>>` with `LegFlagKind` (`Beginning`, `End`, `IssuePointMiddle`) and the point
  `at`, which goes through `map_points` like a bend. `marked_route` keeps its meaning (flagging `all`, or flagged by
  Purple Pen on its own) and wins when both are set; the reader sets `flag_part` only on a leg that is no marked
  route. The three `Course` fields and the `Leg` field have no default in Rust: a caller that builds the struct
  names them (`None`, `false`, `1`, `None`).
- **Reader.** It reads the four values. A first control number below 1 is refused, as `Course.Validate` refuses
  it; the note `course:control-number` is gone. A flag kind with its point is a `flag_part`, so the note
  `leg flagging <kind>` is now given only for an unknown kind or a part without its point. `VariationCourse::expand`
  carries the three course values and the flag parts of its legs.
- **Writer, from scratch.** It writes the attributes where Purple Pen does, in Purple Pen's order (`climb`, `load`,
  `course-length`, `hide-from-reports`), and `control-number` only when it is not 1. `hide-from-reports` is written
  only when true (Purple Pen reads a missing one as false). A first control number of 0 is refused. A flag part is
  written as `flagging` with `kind`, `x`, `y`. Purple Pen refuses a leg whose flagging point is not one of its bends
  (`Leg.Validate`), so a part whose point is no bend is left out and `WriteNote::PartialFlaggingDropped` says so.
- **Writer, patch.** It compares the four course values and the flag part with what the reader makes of the base,
  as `f32`, and changes only the attribute or element that differs; a changed one leaves the others, and the rest
  of the element, as they were. An unchanged base file stays byte for byte. A base flag part whose point is no
  bend (a file Purple Pen would refuse) stays while nothing about the leg changes; once its bends change, it goes
  with a note, as before. A model that has no flag part for a leg whose base has one removes it: the model is
  the authority now, where before the patch left a partial flagging alone.
- **Numbers on the sheet.** `freemapper-render`'s `overprint::labels` is the one place that numbers the controls
  of a normal course; it counts from `first_control_number` now, so a course with `control-number="5"` prints 5, 6,
  7 and so on. `control_count` still counts controls. A score course shows codes. Nothing else in the workspace
  numbers controls from the running index.
- **IOF XML.** The standard has no place for the load, the hide flag, the first control number or a flag part.
  Nothing is written or read there; the IOF reader gives the defaults.
- **Not covered.** What Purple Pen keeps in a course and the model still lacks: `name/@hide-variations-on-map`,
  `labels/@label-kind` beyond the noted values, `options/@score-column`, `options/@description-kind` (the writer
  always writes `symbols`; the patch keeps the base's), `print-area` (also per part), `part-options` (show
  finish), `relay` and `relay-branch`. In `course-control`: `points`, `description-text-line`. The patch keeps all of
  them untouched; a scratch file loses them.

## Consequences
- The structs `Course` and `Leg` have new fields. Code that builds them as struct literals (the apps, their tests)
  has to name them; this is a minor step in 0.x with a changelog entry under "Changed".
- The overprint numbers a course from its first control number; before, it always started at 1.
- A caller that read a partial flagging as a plain leg gets a `flag_part` now and has to draw or ignore it; the
  overprint of `freemapper-render` ignores it.
- courseplan can edit a flag part, the load and the rest in the model and write them back without touching other
  bytes of a Purple Pen file.

Source: freemapper-courseplan slice S4 (docs/superpowers/specs/2026-11-30-m1-lossless-roundtrip-design.md)
