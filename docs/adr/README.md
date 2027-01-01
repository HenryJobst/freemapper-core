# Architecture Decision Records

An ADR records one decision that shapes freemapper-core: what was decided, why, and what it costs if it turns
out wrong. Each ADR ends with a `Source:` line. An ADR that moved here from an app names the app's ADR there.

Numbers start at 0001, follow the order of the decisions and never repeat. The file name is
`NNNN-short-kebab-title.md`. A decision that replaces an older one gets a new ADR, and the old one changes its
status to `Superseded by NNNN`.

| ADR | Decision |
|---|---|
| [0001](0001-one-workspace-of-small-crates.md) | One workspace of small crates |
| [0002](0002-gpl-3.0-or-later.md) | GPL-3.0-or-later (superseded by 0035) |
| [0003](0003-toolchain-pinned-with-the-apps.md) | Toolchain pinned with the apps |
| [0004](0004-dependencies-at-least-two-weeks-old.md) | Dependencies at least two weeks old, own crates exempt |
| [0005](0005-the-contributing-session-owns-a-crate.md) | The contributing session owns a crate |
| [0006](0006-apps-pin-a-tag-and-patch-locally.md) | Apps pin a tag and patch locally |
| [0007](0007-no-network-access-in-core.md) | No network access in core |
| [0008](0008-project-files-never-name-paths.md) | Project files never name paths |
| [0009](0009-writes-never-follow-links.md) | Writes never follow links |
| [0010](0010-fluent-catalogs-supplied-by-the-app.md) | Fluent catalogs are supplied by the app |
| [0011](0011-rule-profiles-validated-against-an-app-schema.md) | Rule profiles are validated against an app schema |
| [0012](0012-the-omap-crate.md) | The omap crate |
| [0013](0013-the-course-crate.md) | The course crate |
| [0014](0014-the-ppen-writer.md) | The .ppen writer |
| [0015](0015-the-georef-crate.md) | The georef crate |
| [0016](0016-course-number-placement-shared-with-courseplan.md) | Course number placement shared with courseplan |
| [0017](0017-description-symbols-in-core.md) | Description symbols in core |
| [0018](0018-the-contract-crate.md) | The contract crate |
| [0019](0019-the-render-crate.md) | The render crate |
| [0020](0020-local-web-pages-shell.md) | The shell for local web pages |
| [0021](0021-the-contract-gate.md) | The contract gate |
| [0022](0022-svg-backend-and-hit-test.md) | SVG backend and hit test |
| [0023](0023-page-builder-in-core.md) | The page builder moves to core |
| [0024](0024-course-layer-in-render.md) | The course overprint moves to the render crate |
| [0025](0025-print-rules-in-core.md) | The print rules move to core |
| [0026](0026-the-update-crate.md) | The update crate |
| [0027](0027-shared-contract-types.md) | Shared types of the contract |
| [0028](0028-printrules-use-the-contract-map-kind.md) | The print rules use the contract's map kind |
| [0029](0029-free-page-and-source-objects.md) | A free page size and the source position of each object |
| [0030](0030-one-look-for-the-suite-pages.md) | One look and one frame for the suite's local pages |
| [0031](0031-backends-leave-out-what-cannot-show.md) | The backends leave out what cannot show |
| [0032](0032-compact-pdf-paths-without-beziers.md) | Compact PDF paths without Béziers |
| [0033](0033-the-compact-path-writer-is-public.md) | The compact path writer is public |
| [0034](0034-iof-xml-event-date-and-organiser.md) | IOF XML event date and organiser |
| [0035](0035-agpl-3.0-or-later.md) | AGPL-3.0-or-later |
| [0036](0036-cargo-deny.md) | cargo-deny checks the dependencies |
| [0037](0037-skrifa-reads-the-fonts.md) | skrifa reads the fonts |
| [0038](0038-housekeeping-gates.md) | The repository checks its own housekeeping |
| [0039](0039-views-of-a-finished-map.md) | Views of a finished map |
| [0040](0040-mutation-properties-complexity-nextest.md) | Mutation tests on the diff, property tests, nextest and a complexity limit |
| [0041](0041-utm-zone-34-and-pl-1992.md) | UTM zone 34 and the Polish grid |
| [0042](0042-crate-layers-as-a-gate.md) | The crate layers are a gate | Accepted | 2026-11-20 |
| [0043](0043-test-count-and-budget.md) | The test count and the test budget are data | Accepted | 2026-11-20 |
| [0044](0044-findings-on-running-tests-and-mutation-tests.md) | Findings on running tests and mutation tests | Accepted | 2026-11-20 |
| [0045](0045-the-page-fonts-are-public.md) | The page fonts are public | Accepted | 2026-11-22 |
| [0046](0046-paper-frames-in-the-contract.md) | Paper frames in the contract | Accepted | 2026-11-27 |
| [0047](0047-more-paper-sizes.md) | More paper sizes | Accepted | 2026-11-28 |
| [0048](0048-etrs89-utm-zones-for-great-britain.md) | ETRS89 / UTM zones for Great Britain | Accepted | 2026-12-03 |
| [0049](0049-course-variations.md) | Course variations from the Purple Pen file | Accepted | 2026-12-05 |
| [0050](0050-course-data-and-leg-flagging.md) | Course data and leg flagging from the Purple Pen file | Accepted | 2026-12-05 |
| [0051](0051-the-ocad-reader.md) | The OCAD reader | Accepted | 2026-12-06 |
| [0052](0052-security-fixes-exempt-from-the-age-rule.md) | Security fixes are exempt from the two-week rule | Accepted | 2026-12-07 |
| [0053](0053-utm-zone-28-for-the-canary-islands.md) | UTM zone 28 for the Canary Islands | Accepted | 2026-12-07 |
| [0054](0054-special-objects-of-the-purple-pen-parity-s3b.md) | More special objects, the look of texts and lines, and white-out masks | Accepted | 2026-12-14 |
| [0055](0055-signage-look-as-an-opt-in-layer.md) | The signage look as an opt-in layer of the suite frame | Accepted | 2026-12-14 |
| [0056](0056-score-points-of-a-stop.md) | Score points of a stop | Accepted | 2026-12-15 |
| [0057](0057-leg-flagged-in-part-in-the-overprint.md) | The course overprint draws a leg flagged in part | Accepted | 2026-12-15 |
| [0058](0058-score-column-and-points-on-the-map.md) | The score column of a score course and the points on the map | Accepted | 2026-12-15 |
| [0059](0059-rectangle-and-ellipse-specials.md) | Rectangle and ellipse special objects | Accepted | 2026-12-18 |
| [0060](0060-ppen-extras-beside-the-event.md) | Event settings, punch data and texts of a .ppen in PpenExtras | Accepted | 2026-12-18 |
| [0061](0061-sport-in-the-contract.md) | The sport in the contract | Accepted, extends ADR 0018 | 2026-12-20 |
| [0062](0062-map-issue-point-in-the-overprint.md) | The course overprint draws the map issue point | Accepted, extends ADR 0057 and 0060 | 2026-12-23 |
| [0063](0063-special-objects-with-the-look-of-the-file.md) | Special objects with the look of the course file | Accepted, extends ADR 0054 and 0059 | 2026-12-23 |
| [0064](0064-the-look-of-the-courses-from-the-file.md) | The look of the courses from the course file | Accepted, extends ADR 0060 and 0063 | 2026-12-24 |
| [0065](0065-texts-of-the-control-description.md) | Texts of the control description | Accepted, extends ADR 0017, 0048 and 0060 | 2026-12-24 |
| [0066](0066-writing-courses-with-forks-and-loops.md) | Writing courses with forks and loops | Accepted, extends ADR 0048 and 0060 | 2026-12-24 |
| [0067](0067-course-parts.md) | Cutting a course into its parts | Accepted, extends ADR 0049 | 2026-12-27 |
| [0068](0068-local-pages-on-a-network-address.md) | A local page may listen on one address of the network | Accepted, extends ADR 0020 | 2026-12-28 |
| [0069](0069-limits-for-connections-of-the-local-server.md) | Limits for connections of the local server | Accepted, extends ADR 0068 | 2026-12-28 |
| [0070](0070-nztm2000-as-a-map-crs.md) | NZTM2000 as a map CRS | Accepted, extends ADR 0015 | 2027-01-01 |
