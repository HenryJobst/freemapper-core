# 0066. Writing courses with forks and loops

Date: 2026-12-24
Status: Accepted, extends ADR 0048 and 0060

## Context
`VariationCourse` (ADR 0048) was read-only. freemapper-courseplan wants to edit forks and loops and give them back to a
`.ppen`, as a new file and as a patch of the linked one. The writer knew only plain courses, and the patch refused a
course that matched a base course with forks.

## Decision
- A caller builds the graph from `Node::new(cc, control_id, stop, next)` and `Split::new(kind, end, members)` and hands
  it to `VariationCourse::from_graph(name, nodes, splits)`, or to `with_graph` on a course that already has name, data
  and legs. Both run the walk the reader runs: unique course-control ids, every node reached, each branch from its start
  to the join once, the depth and letter limits, and the `Shape` refusals. A graph that fails is a `VariationError`.
  The `split` field of a node is ignored: the splits say who is a member. The splits come back in walk order.
- Nothing is written unless `from_graph` or the reader made the course. The fields stay private, so no other course
  exists.
- Course data and legs have accessors and `with_*` methods (`climb_m`, `length_m`, `secondary_title`, `load`,
  `hide_from_reports`, `first_control_number`, `leg`, `with_leg`). `length_m` is new in the reader's result, because the
  patch would otherwise delete a `course-length` it did not know. `LegSpec` is public.
- `write_ppen_variations(event, variations, styles, extras, options)` writes a new file; `write_ppen_full` calls it with
  no variation courses. A variation course sits among the plain courses at its `index`. Course ids are assigned for all
  courses together, the ids of the variation courses come back in `AssignedIds::variation_courses` (a new field).
  Course-controls are numbered after those of the plain courses, node by node; `Node::cc` is not written. The reader
  numbers the nodes in its own order, so a course that was edited reads back as the same graph in another node order.
- `write_ppen_patch_variations(base, event, variations, styles, extras, options)` patches. A variation course is
  matched to the base course by name (by id with `ids_from_base`). A node whose `cc` is one of the base course's
  course-controls keeps that id and is rewritten only where a field changed; every other node gets an id after the
  largest course-control id of the base file; a base course-control that no node names is deleted. Legs and circle gaps
  go through the same plan as for plain courses, so the rules for pairs of controls that two courses share apply. With
  the graph the reader read, a file written by Purple Pen comes back byte for byte.
- A variation course matching a plain base course is refused. An event course matching a base variation course is
  still refused. A base variation course that nothing names stays as it is, as before. Deleting one is still not
  supported.
- The attributes `variation` and `variation-end` follow `control` in the element. No Purple Pen source was at hand, so
  this order is the one of the fixtures; the reader and Purple Pen do not depend on it.

## Consequences
- `AssignedIds` has a new public field. A caller that builds one with a struct literal adds `variation_courses`.
- A leg or circle gap that two courses draw differently is an error for variation courses too.
- Legs of a variation course that the reader found between two controls that no `next` joins are kept and written.

Source: freemapper-courseplan, milestone 4 step 2 (forks and loops written and edited).
