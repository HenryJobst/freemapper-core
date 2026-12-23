# 0062. The course overprint draws the map issue point

Date: 2026-12-23
Status: Accepted, extends ADR 0057 and ADR 0060

## Context
The reader gives a map issue point (Purple Pen `kind="map-issue"`) as a control of kind `Start`. The place on the
marked route to the start was only in `PpenExtras`, which the overprint does not see, so a course with a map issue
point printed two start triangles. The point in the middle of a leg (`map-issue-middle`) was not drawn (ADR 0057),
and the reader dropped it from the leg it belongs to, because that leg is a marked route.

## Decision
- **Model.** `Control::map_issue: Option<MapIssueAt>` holds the place, and `Control::is_map_issue` asks for it. The
  kind stays `Start`, so apps that do not care see what they saw before. A new `ControlKind` would have changed the
  writers and every match in the apps. ADR 0060 kept new fields out of `Control` for the extras; for this one the
  user approved the field on 2026-12-23.
- **Writers.** They still take the place from `ControlExtras::map_issue`. The field on the control is for reading.
- **Leg.** The marked route from a map issue point keeps `flag_part` when its kind is `IssuePointMiddle`. The
  scratch writer writes it. A patch whose event leaves the point out keeps the one in the file.
- **Drawing**, as Purple Pen's `CourseFormatter`: a bar of 2.5 by 0.6 mm (ISOM 2017-2 symbol 702), times the course
  factor, in the upper purple, across the direction of the route. At `Beginning` it is on the point, for a leg with
  `IssuePointMiddle` on its bend, and at `End` there is no bar. The route starts at the point itself and is dashed.
- **Score courses** draw the leg from a map issue point to the start and no other, as Purple Pen does.
- **`flagged_lines`** gives the dashed parts of the legs. `leg_lines` gives the route of a score course too.

## Consequences
Code that builds a `Control` with a struct literal names `map_issue: None`. Sheets change only for courses with a map
issue point. `CourseNote::MapIssueAsStart` stays, for apps that treat the point as a start.

Source: freemapper-print issues #29 and #30.
