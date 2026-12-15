# 0055. Score points of a stop

Date: 2026-12-15
Status: Accepted

## Context
Purple Pen keeps the score of a control in a score course in `course-control/@points`. The reader noted a
non-zero value as `UnknownElement("course-control:points")` and dropped it, and the patch kept the attribute
untouched (ADR 0050, "Not covered"). freemapper-courseplan sets score courses and has to carry the points into
and out of a `.ppen`; freemapper-print builds `Stop` as a struct literal in several places and asked for
`Default` *(agreed with freemapper-print)*.

## Decision
- **Field.** `Stop` gains `points: Option<u32>`. `None` means no score. Purple Pen writes 0 for "none", so a stored 0
  and a negative value read as `None`.
- **Reader.** `course-control/@points` fills `Stop::points` and gives no note. An absent attribute or 0 changes
  nothing for a course without points.
- **Writer.** From scratch and by patch, `points="N"` is written when the field is `Some` and left out when it is
  `None`, so files without points stay byte-identical. The patch replaces, adds or removes the attribute to match
  the model; a base value of 0 counts as `None` and is left alone.
- **`Default`.** `Stop` derives `Default` (empty control code, no kind, no placement, no gaps, no flip, no
  points). It is not `non_exhaustive`.
- **IOF XML.** Unchanged. The reader and writer there have no score field of the stop.

## Consequences
- Code that builds `Stop` as a struct literal names `points` (or uses `..Stop::default()`). This is a minor step
  in 0.x with a changelog entry under "Changed".
- The note `course-control:points` no longer appears.
