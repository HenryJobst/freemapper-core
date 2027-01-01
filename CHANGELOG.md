# Changes

[Deutsche Version](CHANGELOG.de.md)

This file lists all notable changes to freemapper-core, newest first, each with the library it affects. The
format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.59.0] - 2027-01-01

### Added

- `freemapper-georef`, `freemapper-contract`, `freemapper-omap`: maps in NZTM2000 (EPSG:2193, New Zealand). `Crs` knows the grid, its CRS text is read, such maps pass the contract check and the OCAD reader knows their grid code 19000 (ADR 0070).

### Changed

- `freemapper-georef`: `Crs::utm_zone` returns `Option<u8>`, because NZTM2000 is not a UTM zone. Apps that call it have to handle `None`.
- English comes first: `README.md`, `CHANGELOG.md` and the other documents are English, German is in `X.de.md`.

## [0.58.2] - 2027-01-01

### Fixed

- `freemapper-contract`, `freemapper-omap`: maps in UTM 35N and 36N (EPSG:25835 and 25836, Finland, Estonia, Norway) pass the contract check, and the OCAD reader knows their grid codes 8010 and 8011 (freemapper#759).

## [0.58.1] - 2026-12-29

### Fixed

- `freemapper-update`: on Windows, update and rollback failed when another program, a virus scanner for one, held the program file for a moment (error 32). The rename is now retried then too.

## [0.58.0] - 2026-12-29

### Fixed

- `freemapper-web`: Half-sent requests can no longer stall the local server. A device has 15 seconds to send a request head, and at most 64 connections are open at once (ADR 0069).

## [0.57.0] - 2026-12-28

### Added

- `freemapper-web`: a local page can listen on an address of the network, named by `ServeOptions::address`. The default stays 127.0.0.1. The host and origin checks hold for exactly that address, and 0.0.0.0 is refused. `LocalServer::address` returns the address and port (ADR 0068).

### Changed

- `freemapper-web`: `ServeOptions` and `WebError::Bind` have the new field `address`. Code that writes out all of `ServeOptions` adds it or uses `..ServeOptions::new(csp)`.

## [0.56.0] - 2026-12-27

### Added

- `freemapper-course`: `course_parts` cuts a course at its map exchanges and map flips into parts, each an ordinary course named `<course>-<n>`. Control numbers run on, and length and climb are those of the whole course. `part_count` counts the parts without copying anything. `read_ppen_parts` reads from a `.ppen` which parts show the finish and which special objects belong to certain parts only; `share_part_specials` assigns the special objects to the parts, under the name `Course::filter_name` gives (ADR 0067).
- `freemapper-course`: `Stop::is_numbered` tells whether a stop carries a control number.
- `freemapper-render`: the course overprint draws parts by Purple Pen's rules. A control with a map exchange at the end of a part is a circle without the triangle; an exchange point of its own at the end is left out, and the leg runs to it. The finish that an earlier part shows has neither leg nor number; `stop_symbols` returns it last, with the index `stops.len()`. For a part, `applies` and `white_out_clips` expect `Course::filter_name` instead of the course name; for whole courses the two are the same (ADR 0067).
- `freemapper-render`: `BuildReport::orientation_overflow` gives the overflow of the map in portrait and in landscape, so an app can turn the front and the back of a sheet the same way (ADR 0067).

### Changed

- `freemapper-course`: `Course` has the new field `part`. Code that writes the struct out in full adds `part: None` or `..Default::default()`.
- `freemapper-render`: `BuildReport` has the new field `orientation_overflow`. Code that writes the struct out in full adds `orientation_overflow: None`.

## [0.55.2] - 2026-12-26

### Fixed

- `freemapper-omap`: sprint maps that freemapper wrote as OCAD files are read in full. The walkable area comes back as the base area, as in the `.omap`. Water areas, bank lines and paved areas were missing when their symbol number was taken and freemapper had given them the next free one; the reader now finds such symbols by name. This includes files written earlier. Files without freemapper's own symbols are read as before (ADR 0051).

## [0.55.1] - 2026-12-26

### Fixed

- `freemapper-omap`: a sprint map that freemapper wrote as an OCAD file at 1:1000 is read with symbols at their standard size instead of a quarter of it. The reader recognises it by the walkable-area symbol, which schoolyard maps do not have. Schoolyard maps and files without that symbol are read as before.

## [0.55.0] - 2026-12-24

### Added

- `freemapper-course`: courses with forks and loops can be written (ADR 0066). `VariationCourse::from_graph` and `with_graph` build a course from `Node::new` and `Split::new` and check the graph as the reader does; course data and legs have accessors and `with_*` methods. `write_ppen_variations` writes them into a new file and `write_ppen_patch_variations` into an existing one: course-controls whose nodes name one of the base course keep their id, new ones get ids after the largest, and those no node names are deleted.

### Changed

- `freemapper-course`: `AssignedIds` has the new field `variation_courses`, and `VariationCourse` knows the length of the course (`length_m`). Code that builds `AssignedIds` with a struct literal adds the field.

## [0.54.0] - 2026-12-24

### Added

- `freemapper-course`: `VariationCourse::nodes()` and `splits()` expose the graph of a course with forks and loops, with the now public types `variation::Node`, `Split` and `SplitKind`. The graph is read-only; nothing writes it yet.

## [0.53.0] - 2026-12-24

### Added

- `freemapper-course`: `read_ppen_descriptions` reads the texts of the control description from a `.ppen`: the form per course (symbols, text or both), own texts and text lines of controls, text lines of single visits and own symbol texts. `VariationCourse::visits` names the visit behind each stop of a variation, which these lines belong to (ADR 0065).
- `freemapper-course`: `description_symbols::control_text` and `directive_text` turn the symbols into a sentence in German or English, by the rules of Purple Pen and with the own symbol texts of the file. `custom_symbol_text` gives the text for the key (ADR 0065).

### Fixed

- `freemapper-course`: own symbol texts in the old form of a `.ppen` keep their link to the feature for column E symbols (8.x): the reader adds the placeholder `{0}`, as Purple Pen does (ADR 0065).

## [0.52.0] - 2026-12-24

### Added

- `freemapper-render`: `overprint::overprint_with_course_look` draws bold and outlined control numbers, a dot in the centre of each control circle and larger or smaller map issue points and forbidden crosses, as the appearance settings of a course file ask (`CourseLook`). `stop_symbols_with_look` and `number_size_styled` measure the same. The present functions draw as before (ADR 0064).
- `freemapper-course`: `read_ppen_with_appearance` reads courses, styles and appearance settings without failing on punch patterns or long texts of the file's own. A bad setting comes back as an error of its own, and the courses stay readable (ADR 0064).

### Changed

- `freemapper-render`: the crosses of a forbidden route always have a line width of 0.35 mm (times the course factor), as in Purple Pen. Before, they took `line_width_mm`. Nothing changes with the rule profiles, which say 0.35 mm too.

## [0.51.0] - 2026-12-23

### Added

- `freemapper-render`: `overprint::overprint_with_looks` draws special objects as Purple Pen does: lines, rectangles, ellipses and texts with the colour, width, line kind, corner radius, typeface and size of the course file, and the registration mark, optional crossing point, temporary construction and image. `overprint` and `overprint_styled` draw as before (ADR 0063).
- `freemapper-render`: `Overprint::own` (shapes in their own colour and images) and `Overprint::tinted` (shapes in a share of the course colour).

### Fixed

- `freemapper-render`: a curve whose length is not finite is no longer split into 65,536 points.

### Changed

- Breaking: a struct literal of `Overprint` that names every field needs `..Overprint::default()`.

## [0.50.0] - 2026-12-23

### Added

- `freemapper-course`: `Control::map_issue` and `Control::is_map_issue` say that a start is a map issue point and where on the marked route to the start it is. The leg from a map issue point keeps the point in its middle (`map-issue-middle`) in `Leg::flag_part`, and the writer writes it (ADR 0062).
- `freemapper-render`: The course overprint draws the map issue point as Purple Pen does, as a bar and no longer as a second start triangle, also in the middle of a leg. A score course shows the marked route from the map issue point to the start. `overprint::flagged_lines` gives the dashed parts of the legs.

### Changed

- Breaking: a struct literal of `Control` names `map_issue: None`.

## [0.49.0] - 2026-12-22

### Added

- `freemapper-georef`: `Crs::Utm35` (EPSG:25835, Finland; ETRS-TM35FIN is the same projection) and `Crs::Utm36`. `Crs::for_position` never picks them: it stays with zones 28 to 34, so maps at the eastern border of Poland keep their zone. An adapter of Finland names its zone itself.

## [0.48.0] - 2026-12-20

### Added

- `freemapper-contract`: `Sport` (`foot`, `mtbo`) and the contract key `sport` of the sidecar (`Sidecar::sport`, `SidecarSport`). Without the key the map is a foot orienteering map; a name this version does not know is no sport and no error (ADR 0061).

## [0.47.1] - 2026-12-18

### Changed

- `freemapper-course`: the start-element handler of the `.ppen` reader is split into smaller methods. The complexity gate failed on v0.47.0. No behaviour changes.

## [0.47.0] - 2026-12-18

### Added

- `freemapper-course`: `Special::Rectangle` and `Special::Ellipse` (two corners, the look of a line, a corner radius for the rectangle). The reader, writer and patch handle them like the other special objects (ADR 0059). `freemapper-render` draws both as a closed line.
- `freemapper-course`: `PpenExtras` with `read_ppen_full`, `write_ppen_full` and `write_ppen_patch_full` for what a `.ppen` file holds beyond the model: event settings (course appearance, language and colour of the descriptions, punch card, custom symbol texts), the punch pattern, the description text and text lines of controls and stops, and the map issue point (ADR 0060). Without extras the new functions write the same bytes as the `_styled` functions.

### Changed

- Breaking: an exhaustive `match` on `Special` needs two more arms, `Rectangle` and `Ellipse`.

## [0.46.0] - 2026-12-15

### Added

- `freemapper-course`: `Course::score_column` (`ScoreColumn`: `A`, `B`, `H`, `None`) holds Purple Pen's `options/@score-column`, the description column that shows the points of a score course. The `.ppen` reader fills it, the writer and the patch write it only when it is not `A` (ADR 0058). `Course` and `CourseKind` derive or implement `Default`.
- `freemapper-render`: `overprint::ScoreLabelStyle`, `labels_styled` and `overprint_styled` write the number of a score control as `33-5` or `33(5)`; `labels` and `overprint` are unchanged.

### Changed

- Breaking: a struct literal of `Course` names `score_column` or ends with `..Default::default()`.

## [0.45.0] - 2026-12-15

### Added

- `freemapper-render`: the course overprint draws a leg flagged in part (`Leg::flag_part`, `beginning-part` or `end-part`): the flagged part dashed like a marked route, the rest a solid line (ADR 0057). The map issue point in the middle of a leg is not drawn yet.

## [0.44.0] - 2026-12-15

### Added

- `freemapper-course`: `Stop::points` holds the score of a control in a score course (Purple Pen `course-control/@points`). The `.ppen` reader fills it, and the writer and the patch write it, only when it is set (ADR 0055). `Stop` derives `Default`.

### Changed

- `freemapper-course`: `Stop` has a new field `points`. A program that builds `Stop` as a struct literal names it, or writes `..Stop::default()`. `read_ppen` no longer gives the note `course-control:points`.

## [0.43.0] - 2026-12-14

### Added

- `freemapper-web`: the signage look as an opt-in layer (ADR 0055). `suite/suite-signage.css` and `suite/icons/*.svg` are served below `/{token}/suite/`. Every rule applies only with `class="frame signage"` on `<body>`; without the class every page stays as it was, and so do `suite.css`, the token names and the blue. With the class, frame, controls, tree, dialogs and notices get the flat look with an orange accent and pictograms, light and dark.

## [0.42.0] - 2026-12-14

### Added

- `freemapper-course`: `Special::RegistrationMark`, `OptionalCrossing`, `TemporaryConstruction`, `Image` and `Descriptions` are read and written from scratch and by patch; the reader no longer notes them (ADR 0054).
- `freemapper-course`: `SpecialStyles` with `TextStyle`, `LineAppearance`, `LineKind` and `SpecialColor` hold font, box and colour of a text and the appearance of a line. `read_ppen_styled`, `write_ppen_styled` and `write_ppen_patch_styled` read and write them.
- `freemapper-course`: a text special object can be written, from scratch and by patch.
- `freemapper-render`: `overprint::white_out_clips`, `WhiteOutClips` and `MAX_WHITE_OUTS` make the masks of a course's white-outs. The caller adds them to `RenderedPage::map_clips`; `overprint` itself still draws nothing for a white-out.

### Changed

- `freemapper-course`: `Special` has five more variants. A program that matches it exhaustively needs a branch for each. `Special::Text` and `Special::Line` keep their fields.
- `freemapper-course`: `read_ppen` returns the descriptions special as `Special::Descriptions` and no longer gives the note `special:descriptions ignored (layout decides)`; registration mark, optional crossing point, temporary construction and image no longer give `UnknownElement` notes either. `rectangle` and `ellipse` still do.

## [0.41.1] - 2026-12-09

### Changed

- The workspace pins Serde to 1.0.230 because 1.0.229 was yanked.

## [0.41.0] - 2026-12-07

### Added

- `freemapper-georef`: `Crs::Utm28` for ETRS89 / UTM zone 28N (EPSG:25828), the Canary Islands. `Crs::for_position` picks zone 28 west of 12° W; Galicia and Portugal stay in zone 29 (ADR 0053).
- `freemapper-omap`: `read_ocd` reads OCAD grid code 63001 as EPSG:25828.
- `freemapper-contract`: the rule `CrsKnown` also accepts EPSG:25828.

### Changed

- `freemapper-georef`: `Crs` has one more variant, `Utm28`. A program that matches `Crs` exhaustively (in freemapper the table of OCAD grid codes) needs a branch for `Utm28`; for OCAD that is code 63001.

## [0.40.0] - 2026-12-07

### Added

- `freemapper-contract`: `MapKind::scale_range` (sprint 1:500 to 1:8000, forest 1:5000 to 1:25000, schoolyard 1:1000 only), `MapKind::is_usual_scale` and `MapKind::symbol_enlargement` (base scale divided by drawing scale, between 1.0 and the new constant `MAX_SYMBOL_ENLARGEMENT` of 4.0; 1.0 for the schoolyard).

### Changed

- `freemapper-printrules`: `standard_enlargement` and `symbol_factor` accept every whole scale inside the range of the map kind (`MapKind::scale_range`), also without a row in the scale table; the enlargement then comes from `MapKind::symbol_enlargement`. `is_standard` stays `false` for such scales. The text of `ScaleError` names the range (`1:500 to 1:8000`) instead of the table scales. `course_symbols` (`RuleSet::course_factor`) enlarges course symbols for a scale without a row inside the range of the map kind by `MapKind::symbol_enlargement` too; outside the range it stays 1.0.
- `freemapper-contract`: `drawing_scales` keeps its name but now means the usual scales; for sprint these are 1:3000, 1:4000 and 1:5000. The rule `ScaleAllowed` checks against `scale_range`: every whole scale in the range of the kind is allowed, sprint 1:3000 now too. Code that read `drawing_scales` as the list of allowed scales uses `scale_range` instead.

### Fixed

- `freemapper-omap`: `read_ocd` now reads an `.ocd` with a scale denominator below 4000 (such as 1:3000) with the ISSprOM symbols enlarged by 4000 divided by the scale denominator (at most 4), the way freemapper writes a sprint map at that scale. Until now the symbols came in at their base size, and freemapper-print printed an `.ocd` written by freemapper at 1:3000 with symbols at 75 % of the standard size, at 1:2000 at 50 %. At 1:4000, 1:5000 and larger denominators, for the school set and at 1:1000 nothing changes: freemapper writes schoolyard maps at 1:1000, and a schoolyard map without a symbol that only the school set has reads as ISSprOM. New are `SymbolSet::issprom_2019_enlarged` and `symbol_set::issprom_enlargement`; the formula is the one of `MapKind::symbol_enlargement`, and a test in the contract crate keeps the two equal (decision 0051).

## [0.39.0] - 2026-12-07

### Security

- `freemapper-update`: `serde_json` 1.0.157 instead of 1.0.154 (RUSTSEC-2026-0649: a `RawValue` taken from a `Map` was not checked as JSON). `freemapper-update` does not read a `RawValue` from a `Map`; the update keeps `cargo deny` green. The version is younger than two weeks; ADR 0052 allows that for security fixes. An app that moves to this release gets 1.0.157 for its own `serde_json` too and needs the same exemption in its age rule.

## [0.38.0] - 2026-12-06

### Added

- `freemapper-omap`: `read_map_file` reads OCAD files (`.ocd`, file format 12 and later) as well as `.omap` and `.xmap`. It decides by the first bytes (`0x0CAD`), never by the extension, so an `.omap` named `.ocd` and the reverse both read. Bytes that are neither keep the old messages. `ocd::read_ocd` and `ocd::is_ocd` are public. Symbols are mapped by their OCAD number to the embedded sets ISSprOM 2019 or school map 2019; colours come from the set, not from the file. The reader refuses a file below version 12, a damaged file (every offset, count and chain is checked, and index blocks that overlap are refused), a file without a usable scale parameter, and a file in which no object maps to a symbol, and names the numbers it saw (the first 20). A forest map (ISOM) is not recognised as one: its numbers are matched against ISSprOM, so objects whose numbers happen to fit print with sprint symbols and no note says so. Rotated area patterns, double-line gaps and map notes are not read. A symbol number from 999000 up never maps, because freemapper's writer uses it for symbols it cannot number (ADR 0051). An `.ocd` and the `.omap` it was written from do not give byte-equal renders: the writer rounds the OCAD origin to whole metres, OCAD has no combined scale factor, the colour tables differ and the walkable-area fill is left out. The core tests compare grid positions with a tolerance of 0.012 mm on paper, and an app that compares rendered output of the two does the same (ADR 0051).
- `freemapper-omap`: `MapDocument::import_notes` lists what an import left out, with the stable codes `ocd_symbol_unmapped`, `ocd_mostly_unmapped`, `ocd_object_unsupported`, `ocd_template_ignored`, `ocd_hidden_ignored`, `ocd_objects_cut` and `ocd_sheet_objects_ignored` (`ImportNote`, `ImportSeverity`; the codes are constants in `ocd`). Each note carries the symbol numbers and an object count; the numbers are the raw OCAD values, so 0 and negative numbers (-2 graphic, -3 image) occur. `ocd_sheet_objects_ignored` (Info) covers the objects of freemapper's own sheet symbols 990 to 994 (walkable-area fill, title, texts, scale bar), which the reader recognises by number, object type and symbol name and does not count as unmapped. It does not import the walkable-area fill, so a freemapper-written `.ocd` prints without it. The list is empty for `.omap` and `.xmap`.

### Changed

- `freemapper-omap`: `MapDocument` has the new public field `import_notes`, so code that builds it with a struct literal names `import_notes: Vec::new()`. `ImportNote` and `ImportSeverity` are `#[non_exhaustive]`: build an `ImportNote` only inside this crate, and match `ImportSeverity` with a wildcard arm.

## [0.37.0] - 2026-12-05

### Added

- `freemapper-course`: `Course::load` (`options/@load`), `Course::hide_from_reports` (`options/@hide-from-reports`) and `Course::first_control_number` (`first/@control-number`), and `Leg::flag_part` (`LegFlagPart`, `LegFlagKind`) for a leg that Purple Pen flags only in part (`beginning-part`, `end-part`, `map-issue-middle`, with its point). `read_ppen` reads them, `write_ppen` writes them in Purple Pen's attribute order, and `write_ppen_patch` changes only what differs from the base file and keeps every other byte. Purple Pen refuses a flag point that is no bend of the leg, so the writer leaves such a part out and gives `WriteNote::PartialFlaggingDropped`. IOF XML has no place for these values. `freemapper-render`: the overprint numbers the controls of a normal course from `first_control_number` (ADR 0050).

### Changed

- `freemapper-course`: `Course` and `Leg` have new public fields, so code that builds them with struct literals names `load: None`, `hide_from_reports: false`, `first_control_number: 1` and `flag_part: None`. `read_ppen` refuses a first control number below 1 and no longer notes `course:control-number`; it notes `leg flagging <kind>` only for an unknown kind or a part without its point. A patch removes the flagging of a leg whose model has no `flag_part`; before, it left a partial flagging alone (ADR 0050).

## [0.36.0] - 2026-12-05

### Added

- `freemapper-course`: `read_ppen_with_variations` also reads the forks and loops of a Purple Pen course as a `VariationCourse`, with `RefusedCourse` and `VariationError` for courses it cannot read. `VariationCourse` counts the variations without listing them (`count`), gives variation codes by Purple Pen's rule (`codes`, `first_codes`, `variation_path`) and turns a code into an ordinary course `<course> <code>` with `expand`. `share_specials` and `variation_name` come with it (ADR 0049).
- `freemapper-course`: `read_team_assignments` reads the team table (`TeamAssignments`) from Purple Pen's IOF XML 3.0 export; `codes_by_family` gives the variation codes per course family in row order. Team legs without a course family stay in `TeamAssignments::legs`; a caller that needs them matches `<course> <code>` itself (ADR 0049).
- `freemapper-course`: `Course::points`, `Special::points` and `CourseEvent::points` count the points the output budget of a read counts. `RefusedCourse` has `index` and `print_scale_hint` like the readable courses. `Shape` names the shape in `VariationError::Unverified`; `VariationError` and `CodeError` are `#[non_exhaustive]`. The reader refuses a loop at the start of a course, because no Purple Pen sample shows one (ADR 0049).

### Changed

- `freemapper-course`: `read_ppen` no longer gives an `UnknownElement` note for a `<variation-naming>` element at course level. This is the only change in behaviour; all other courses and notes stay the same (ADR 0049).

## [0.35.0]

### Added

- `freemapper-georef` and `freemapper-contract` support ETRS89 / UTM zones 29N, 30N and 31N for maps in Great Britain (ADR 0048).

## [0.34.0] - 2026-11-28

### Added

- `freemapper-render`: `Paper` has the values `A6`, `A5` and `A2` besides `A4` and `A3`; `size_mm` gives their portrait sizes. A page of another size still takes `PageSpec::page_mm` (ADR 0047).

### Changed

- `freemapper-render`: code that matches `Paper` without a wildcard must handle the three new values; no app does so today.

## [0.33.0] - 2026-11-27

### Added

- `freemapper-contract`: reserved words for paper frames in `tags`: the source `paper-frame`, the keys `freemapper:paper` (`A6` to `A2`) and `freemapper:orientation` (`landscape`, `portrait`) and the file `templates/paper-frame.omap`. The rule `NoPaperFrameInMap` in `check` keeps the template from passing for a map. `check_paper_frames` checks the template itself: only frames, both tags with an allowed value, a closed line, the map's georeferencing. A fifth fixture `paper-frames` holds an A4 portrait and an A5 landscape frame. `Fixture::paper_frame_omap` and `Expected::paper_frames` give the values a reader must find, and `write_into` puts the template where a project folder has it (ADR 0046).

### Changed

- `freemapper-contract`: `Rule`, `Fixture` and `Expected` have new variants and fields. Code that lists every `Rule` or builds a `Fixture` or `Expected` by hand must add them; no app does so today.
- The mutation gate builds with every feature (`.cargo/mutants.toml`), as the test run does. Without them, code behind a feature such as `fixtures` went untested (ADR 0046).

## [0.32.0] - 2026-11-22

### Added

- `freemapper-render`: `fonts::PageFonts` and `fonts::FontObjects` are public, so an app that writes its own PDF page can embed the Arimo subset and show letters such as ł, č or ř (decision 0045). The PDFs the core writes stay the same.
- Decision 0044 records what running the tests and the mutation gate has shown: the exit codes of `mutants`, a test that pins the value of a changed calculation, the order `tests --fix` before `badges.sh`, no whole-workspace mutation run as a gate and no mutation runs next to timing measurements.

## [0.31.2] - 2026-11-20

### Fixed

- `freemapper-render`: The refreshment point (cup) produced NaN coordinates when its size was not larger than the line width. It now collapses to a point at the centre.

### Added

- Two badges in the READMEs: the number of tests and the test budget (2 min). `docs/tests.json` holds both; `scripts/check.sh tests` counts the `#[test]` in the sources and fails on a difference (`tests --fix` rewrites it), and the Linux test run in CI fails when it exceeds the budget (ADR 0043).
- `scripts/check.sh architecture` fails when a crate depends on a sibling its row in the layer table does not list, or on a third-party crate that belongs to another crate (web stack, PDF and font stack, update archives and hashes, localisation); a new crate has to be placed in a layer (ADR 0042).

## [0.31.1] - 2026-11-20

### Fixed

- `freemapper-omap`: the view `no-north-lines` (and `brown-only`) left the north lines on the map, because it compared the code `601` with the codes `601.1` to `601.4` of the symbols. It now takes the whole family, 601 and its sub-numbers.

## [0.31.0] - 2026-11-20

### Added

- CI mutates the Rust lines a branch changes (`cargo-mutants --in-diff`, job `mutants`) and fails when a test does not catch a mutant; a job `hack` checks every combination of features; `scripts/check.sh complexity` fails above the cognitive complexity of 33 (`clippy.toml`). No SBOM: the core ships libraries only (ADR 0040).
- `freemapper-omap`: a property test for `View::parse` and its canonical form, with `proptest` (ADR 0040).
- `freemapper-georef`: `Crs::Utm34` (EPSG:25834), `Crs::for_position` (the zone by longitude: 32, 33 or 34) and `Pl1992`, the Polish national grid EPSG:2180 as a source grid with `forward` (ADR 0041).

### Changed

- The `check` job runs the tests with `cargo-nextest`, 14 s instead of 101 s, and the doc tests with `cargo test --doc` (ADR 0040).

## [0.30.1] - 2026-11-20

### Added

- `freemapper-omap`: `View::file_token()` is the canonical form as a file name (`no:505,506` becomes `no-505_506`), so freemapper and freemapper-print name files alike.
- `freemapper-omap`: `SymbolColours::from_xml(colors_xml, symbols_xml)` reads the colours of the symbols from the text fragments of a symbol set too, for programs with a symbol set type of their own (ADR 0039).

## [0.30.0] - 2026-11-20

### Added

- `freemapper-omap`: the module `view` selects from a finished map what a view keeps (ADR 0039): the presets `no-paths`, `brown-only` and `no-north-lines`, the lists `no:<codes>` and `only:<codes>`, combined with `+`. `View::parse` reports errors as data, `View::keeps` also answers for codes without an object, `View::keeps_frame` recognises the frame of the map, and `SymbolColours` reads the colours of the symbols from the symbol set.
- The READMEs carry badges for line coverage, MSRV, ADRs, the number of checks and the licence. `scripts/badges.sh` writes them from the data in the repository, and the check fails when they are out of date (amendment to ADR 0038).

### Changed

- The coverage job reports the measurement on every run and catches a `docs/coverage.json` that is not committed yet; both were invisible before.

## [0.29.1] - 2026-11-19

### Added

- `scripts/check.sh` bundles the gates for the licence line, the spelling of the English documents, internal links, secrets in the history, declared but unused dependencies, action pins, the ADR index, the changelog pair, rustdoc without warnings, line coverage and the MSRV (ADR 0038). Every Rust file carries the line `// SPDX-License-Identifier: AGPL-3.0-or-later`.

### Changed

- `default-features = false` for `freemapper-contract` now stands on the workspace entry instead of on the dependency of `freemapper-printrules`. The build stays the same, but the manifest reads with cargo before 1.99 again, so the MSRV stays at 1.88; a CI job checks it with 1.88.0.
- freemapper-printrules: the unused dependency `serde` is gone.
- Line coverage is measured: 92.4 %. `docs/coverage.json` holds the measurement, the floor sits at 90.0 %, and a run below it fails.

## [0.29.0] - 2026-11-15

### Changed

- freemapper-render: reads the embedded Arimo faces with `skrifa` 0.49.0 instead of the unmaintained `ttf-parser` (RUSTSEC-2026-0192, ADR 0037). The functions of `fonts` stay as they are and every golden file is unchanged. The ignore for the advisory leaves `deny.toml`. A program that depends on `ttf-parser` itself replaces it separately.

### Added

- CI: `cargo deny check` (`deny.toml`) checks the licences, advisories, bans and sources of the dependencies on every push (ADR 0036). `ttf-parser` (RUSTSEC-2026-0192, unmaintained) is ignored until a replacement is decided.

## [0.28.0] - 2026-11-15

### Changed

- Licence: every crate is AGPL-3.0-or-later instead of GPL-3.0-or-later (ADR 0035). Whoever runs a modified version as a network service must offer its source. The OpenOrienteering Mapper symbol sets and test maps keep GPL-3.0. Releases up to 0.27.0 stay GPL-3.0-or-later.

## [0.27.0] - 2026-11-14

### Added

- freemapper-course: `read_iof_xml` reads the date (`Event/StartTime/Date`) and the organiser (`Event/Organiser/Name`) into `CourseSource::event_date` and `CourseSource::organiser` (ADR 0034). Both are text as the file writes them; the Purple Pen reader sets both to `None`. Code that builds `CourseSource` by hand adds the two fields.

## [0.26.0] - 2026-11-13

### Added

- freemapper-render: the compact path writer of the PDF backend is public as `pdf_path` (decision 0033), so freemapper's own PDF writer can use it. `pdf_path::write_path(content, rings, closed, paint)` writes the rings of one path into a `pdf_writer::Content` (pdf-writer 0.15.0) in page points with y up, as `(f32, f32)`, rounded to 1/1000 point. It ends with the operator `Paint` names: `FillNonZero`, `FillEvenOdd`, `Stroke`, `ClipNonZero` or `ClipEvenOdd`. A small fill or stroke goes inside `q`, a translation to its first point, and `Q`, which the function closes itself; the caller sets colour and line style before the call. A coordinate that is not finite returns `NotFinite` and writes nothing. `STEPS_PER_PT`, `SMALL_MM` and `MIN_RELATIVE_POINTS` are public. `write_pdf` writes its paths with the same code; its PDFs stay the same byte for byte.

## [0.25.0] - 2026-11-13

### Added

- freemapper-contract: the sidecar can name the contour interval, as the table `[contours]` with `interval_m` (decision 0018). freemapper writes it only when it is not the kind's, for example 2.5 m for a forest map in flat land. `Sidecar::contour_interval_m` gives it in metres, else `None`, and then the kind's interval applies. A value that is no positive number counts as absent. `CONTRACT_KEYS` has five keys instead of four for it; `Sidecar` has the field `contour_interval_mm`.

## [0.24.0] - 2026-11-13

### Changed

- freemapper-render: `write_pdf` and `MultiPagePdf::add_page` write paths compactly (decision 0032). Path coordinates are rounded to 1/1000 point. A small fill or stroke, four points or more within a square of 7 mm such as the dot of a point symbol or a control circle, is written relative to its first point, so repeated symbols give the same numbers and deflate stores them once. freemapper-print's 13 example sheets of the Gleisdreieck and Rummelsburg sprint maps shrink by 76 to 82 %, from 25.8 MB to 5.37 MB together; training sheet A goes from 2.6 MB to 533 KB. Large pages are written in about a third of the time. The PDF still holds every point; Béziers fitted to the polylines were measured and left out, because they saved only 8 % more and poppler drew small dots as diamonds. Rasterised directly at 150 dpi with poppler, 66 of 41 million pixels of the 13 sheets differ by more than 32 of 255 levels, where a thin hatch line lands one pixel column over. Texts, images, `RenderedPage` and the SVG backend stay the same. Apps change no code; an app that compares committed PDFs writes them again.

## [0.23.0] - 2026-11-13

### Changed

- freemapper-contract: the map kind `forest` has drawing scales, 1:7500, 1:10 000 and 1:15 000 (ISOM 2017-2), so freemapper writes it (`is_written_by_freemapper`). A reader accepts forest maps at these scales now; before, `check` reported them as an unknown kind. freemapper-print and freemapper-courseplan need no code change.

## [0.22.0] - 2026-11-12

### Changed

- freemapper-render: `write_pdf` and `MultiPagePdf::add_page` no longer write map objects and course overprint that lie wholly outside the visible frame (decision 0031). Sheets whose frame shows part of the map get smaller. freemapper-print's example sheets of a 1.4 MB sprint map at 1:4000 shrink by 15 to 30 %, from 3.6 or 3.7 MB to between 2.6 and 3.2 MB; a sheet that shows one corner of the map goes from 252 KB to 38 KB. Rasterised, the PDFs match the old ones pixel for pixel (pdftoppm, 6 to 300 dpi); the bytes change. A shape is written when its ink box may reach the frame: its points with half the line width, miter tips, square caps and glyph outlines, plus 5 mm, because anti-aliasing at the frame mixes shapes just outside it into the edge pixels. `RenderedPage`, `BuildReport` and the hits stay the same. Missing glyphs and numbers a PDF cannot hold are still reported for shapes that are left out. The SVG backend leaves out by the same rule and so keeps a few more shapes at the edge of the view. Apps change no code; an app that compares committed PDFs writes them again.

## [0.21.1] - 2026-11-11

### Added

- freemapper-web: `suite.css` has the token `--on-accent` for text on a surface filled with `--accent` (light `#ffffff`, dark `#1c1c1e`) and the class `button.primary` for the main action of a view (decision 0030, addendum).

## [0.21.0] - 2026-11-11

### Added

- freemapper-web: the suite page frame (decision 0030). `serve` serves five shared files below `/{token}/suite/`, behind the same checks and headers as the app's routes: `suite.css` with the tokens, light and dark (accent `#0b6bcb`, dark `#6cb0ff`), and the base elements, and the modules `api.js`, `texts.js`, `status.js` and `tree.js` from freemapper-courseplan's editor. Any other name below `suite/` gets 404. `revision` computes the revision of a file (FNV-1a 64, 16 hex digits), `REVISION_HEADER` is `x-freemapper-revision`. `stale` answers 409 with `{ "error", "revision" }`, `refused` 422 with one sentence as plain text. `texts_language` gives the page texts the fixed language, else `de` or `en` from `Accept-Language` by q-value, else English. With the feature `page-rules`, `check_page_rules` checks a page's files for inline scripts, inline handlers, `javascript:` URLs, sources from the network and size; `suite_assets` hands the suite's files to that check.

## [0.20.0] - 2026-11-11

### Added

- freemapper-render: `PageSpec::page_mm` sets a page of any size from 10 mm to 5080 mm a side instead of A4 or A3 (decision 0029). A size outside that range is `BuildError::PageSize`; nothing is clamped. `BuildReport::source_objects` gives each object number a hit carries its position in the map, which differs from the number once an object is skipped.

## [0.19.0] - 2026-11-11

### Changed

- freemapper-printrules: `scale::MapKind` is the type of `freemapper-contract` now (decision 0028), one type for the suite. `MapKind::allowed_scales()` and `MapKind::proposed_contour_interval_m()` become the functions `scale::allowed_scales(kind)` and `scale::proposed_contour_interval_m(kind)`. A test checks that every scale freemapper draws is in the profile's table.

## [0.18.0] - 2026-11-11

### Added

- freemapper-contract: shared types for the three apps (decision 0027, stage 4 of the contract test). `MapKind` is the one definition of the map kind (`sprint`, `schoolyard`, `forest`) with `name`, `from_name`, `base_scale` and `drawing_scales`, the scales freemapper writes a kind at. `Sidecar::parse` and `Sidecar::next_to` read the contract keys of `freemapper.toml`; an unknown map kind comes back as `SidecarKind::Unknown` with its name and is no error. `ObjectClass::of` sorts the tags of an object into an object class. The module `tags` holds the reserved words: tag keys, sources, the role `scale-bar`, the names of the two parts, the sidecar's file name and its contract keys.

### Changed

- freemapper-contract: census, vocabulary and rules sit behind the feature `check`, which is on by default; `fixtures` turns it on. With `default-features = false` the crate holds the shared types only and does not need `freemapper-omap`. The rule `ScaleAllowed` reads the scales from `MapKind::drawing_scales`. A number in the sidecar that does not fit `u32`, such as a negative scale, counts as missing.

## [0.17.0] - 2026-11-11

### Added

- freemapper-update: new library for the apps' self-update from signed releases (decision 0026). It holds the manifest, the minisign check against a key list, versions, the `check_url` host rule, check record and mode, swapping the running executable with a way back and clean-up, and `install` with verification before the swap. An install lock holding its holder's token keeps two installs apart; one that loses it to a second install after 15 minutes stops before the swap. A check's outcome gives version, release date, notes link and download size. `ProcessRunner::new(app.name)` expects the app's name from `--version`, also when the executable was renamed. It has no network access: the apps bring it through `UpdateSource`. No release build accepts the test keys under `tests/keys`.

## [0.16.1] - 2026-11-11

### Changed

- freemapper-course: the shared placement cases (`tests/fixtures/placement/cases.toml`) now assume the number box the renderer draws: 0.8083747 × height per digit (the Arimo advance, checked by a test in freemapper-render) instead of 0.6 × height. The expected values of `numbers_avoid_each_other` and `mixed_course_4` change. `place_course_numbers` itself is unchanged; it takes the box size from the caller.

## [0.16.0] - 2026-11-11

### Added

- freemapper-printrules: the print rules from freemapper-print, unchanged in behaviour (decision 0025): the profile `iof-print`, the rule set, the map kinds and the symbol size table by print scale. `scale::course_symbols(kind, print_scale)` gives the course symbol sizes and the course factor for `freemapper_render::overprint::overprint`. With the feature `test-support`, `rules::load_for_tests` and `rules::embedded_text` are public.

## [0.15.0] - 2026-11-11

### Added

- freemapper-render: the course overprint from freemapper-print, unchanged in behaviour (decision 0024). `overprint::overprint` draws one course (start, controls, finish, crossing points, legs, special objects, control numbers) as the lower and upper purple of a `RenderedPage`, in the size the caller gives; `overprint::on_map` places the lower layer among the map colours. `CourseSymbolSizes` moves along. The crate now depends on `freemapper-course`.

## [0.14.1] - 2026-11-11

### Fixed

- freemapper-render: Bézier curves are flattened only up to one million points per path. One curve can need up to 65,536 points, so a crafted map could multiply the work of a page build before the page budget applies. Once the limit is reached, the remaining curves of the path become one chord each. Ordinary maps are unchanged.

## [0.14.0] - 2026-11-11

### Added

- freemapper-course: `description_symbols::ids(standard)` lists every symbol id of a description standard in file order, each once. `symbol_kind` gives the column for each.

## [0.13.0] - 2026-11-11

### Added

- freemapper-render: the page builder from freemapper-print, unchanged in behaviour (decision 0023). `build::build_page` turns a `MapDocument` into the `RenderedPage` the PDF gets, plus a `BuildReport` with the page fields of print's `PrintReport` under the same names. `PageSpec` takes the symbol factor and the geometry factor as numbers; the scale rules (map kind, allowed scales, factors) stay in print. `Paper`, `Orientation`, `PAGE_MARGIN_MM`, `MAX_UNITS_PER_PAGE`, `frame_box`, the tags `SHEET_TAG`, `SCALE_BAR_TAG`, `BASE_TAG`, the map part `BASE_PART` and `is_sheet_object`, `is_base_object`, `is_north_line` move along with it. `build_page_within` takes another page budget, for tests. The crate now depends on `serde`.

## [0.12.0] - 2026-11-11

### Added

- freemapper-render: SVG backend for the browser editors (decision 0022). `svg::write_svg` writes a `RenderedPage` as SVG in the same order as the PDF, with masks as clip paths and the course overprint with `mix-blend-mode:multiply`. The viewBox is in page mm; `SvgView` picks the part of the page and the pixels per mm, and shapes outside it are left out. Texts are Arimo glyph outlines, images PNG data URIs, and colours go from CMYK to sRGB by r = 255 · (1 − c) · (1 − k). A page beyond `svg::MAX_UNITS` gives `SvgError::TooLarge`.
- freemapper-render: `RenderedPage::mapping` returns the page mapping `PageMapping` between the map (mm at the print scale) and the page (mm). `RenderedPage::hits_at` lists the map objects under a page point, topmost first, and respects the clip rectangle, the masks and the fill rules (decision 0022).
- freemapper-contract: when the crate or freemapper-omap changes, CI now runs the contract tests (`contract_*`) of freemapper-print and freemapper-courseplan against the new state (decision 0022). A red run means the change breaks a reader; the reader then learns the new form first, and core is released after that.

## [0.11.0] - 2026-11-11

### Added

- freemapper-web: new crate with the shell for local web pages (decision 0020), generalised from the area selection of freemapper. `serve` binds 127.0.0.1 (port 0 picks a free one), puts a random 128-bit token in front of the app's routes and guards them: only the hosts `127.0.0.1:PORT` and `localhost:PORT` are served, an `Origin` that is sent must be the page itself, and every response carries `Cache-Control: no-store` (unless the handler sets its own), the app's Content-Security-Policy, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer` and `X-Content-Type-Options: nosniff`. With `ServeOptions::strict_post`, a request that changes state also needs an `Origin` and the content type `application/json` or `application/octet-stream`. `embedded` serves rust-embed files, `open_browser` starts the browser, `LocalServer::shutdown` and `finished` stop and await the server.

## [0.10.0] - 2026-11-10

### Changed

- freemapper-contract: `Expected::title` is now `Option<String>`, because maps from freemapper 0.9.0 have no title in the sidecar file. Reader tests compare with `expected.title.as_deref()`. `Expected::map_kind` can be `unknown`; a reader test that looks the kind up must handle that case. New: `Expected::breaks` with the rules a fixture breaks on purpose.

### Added

- freemapper-contract: two fixtures for the readers (decision 0018, addendum). `legacy-0.9.0-scale-bar` is a map from freemapper 0.9.0 with the old tag on the scale bar and without a title. `future-kind` has a kind, a key and a role no reader knows. `fixtures/README.md` names the source of each fixture.

## [0.9.0] - 2026-11-10

### Added

- freemapper-render: new crate with the renderer of freemapper-print, moved over with its behaviour unchanged (decision 0019). It draws OOM symbols into the render page model (`page`), writes PDF (`pdf`) and carries the Arimo fonts with their text metrics (`fonts`). Its only suite dependency is freemapper-omap. The feature `test-support` exposes `pdf::content_of`, `draw::work_units` and `draw::BUDGET_SLACK` for the apps' tests. The page builder (`print.rs`) stays in freemapper-print for now.

## [0.8.0] - 2026-11-10

### Added

- freemapper-contract: new crate with the contract between freemapper and its readers freemapper-print and freemapper-courseplan (decision 0018). `census` counts the objects of a map per object class (sheet objects, base area, north lines, content) and returns the boxes of content and of sheet objects. `Vocabulary::of` collects the words of a map and its sidecar file, and `check` tests twelve rules for freemapper's output. Map and sidecar file go in as text; no type of freemapper-omap is part of the API.
- freemapper-contract: the feature `fixtures` embeds two maps written by freemapper 0.9.2, `schoolyard-1000` and `sprint-4000`. Each comes with `expected.toml` and `vocabulary.toml`. An app lists the crate under `[dev-dependencies]` with this feature. `Fixture::write_into` puts map and sidecar file into a folder, and `Fixture::expected` says what a reader must derive from them.

## [0.7.0] - 2026-11-10

### Added

- freemapper-course: `MapGrid` (feature `fit`) converts between a map position (mm, x right, y down) and latitude and longitude: `MapGrid::of(&MapGeoref)`, `latlon_of`, `map_mm_of`. The fit uses the same conversion.

## [0.6.1] - 2026-11-10

### Fixed

- freemapper-course: `placement::candidate` wraps directions above 360° before rounding, not after. Newly placed directions carry no float noise any more (102.4 instead of 102.39999999999998).

## [0.6.0] - 2026-11-10

### Added

- freemapper-course: `placement::place_course_numbers` places all numbers of a course in running order. The
  search comes from `auto_place` in freemapper-courseplan (its decisions 0030 to 0032). Kept numbers
  (`NumberStop::kept`) stay where they are, and the others keep clear of them. Each placed number blocks the
  ones after it, and the circles and legs of the course count as overprint. The map obstacles go into one grid
  per course. Also added are `CourseNumbers`, `NumberStop`, `NO_LEGS_DIRECTION_DEG` (45 degrees at a control
  without legs), `Rect::UNBOUNDED` and `GapRange::strictest`, which combines several `number_gap` rules into
  the largest minimum and the smallest maximum. The existing items of `placement` stay as they are. Decision
  0016.
- freemapper-course: The module `description_symbols` holds the IOF control description symbols with their
  drawings and German and English texts from Purple Pen's `symbols.xml` (BSD licence). It comes from
  freemapper-print (`describe::symbols` there), and the file sits unchanged in `data/`. Compared with there it
  has `TextLang` instead of `SheetLang`, `symbol_kind` (the column a symbol belongs in) and `exists`. The
  module also maps between Purple Pen ids and IOF 2024 numbers. `iof_2024` is courseplan's forward mapping.
  `ppen_symbol` and `ppen_columns` go back and return only ids that the standard has and that Purple Pen
  offers in that column. They swap the cardinal and diagonal forms of 0.1 and 0.2, and write plain 9.1 and 9.3
  as `high` with a note. They refuse symbols a 2004 file lacks (2.10, 15.6, 5.23 and 5.24 of 2024) and put
  `single` into column F (`10.1single`). "Between" (12.14) keeps D and E and gets the plain `11.15`. Decision
  0017.

## [0.5.2] - 2026-11-10

### Added

- freemapper-georef: `TransverseMercator::inverse` converts easting and northing back to latitude and longitude for any UTM zone, both hemispheres and any ellipsoid (Krüger series to n^6). A round trip through `forward` is off by less than 1e-9 degrees (about 0.1 mm).

### Changed

- freemapper-georef: `Crs::inverse` uses the new inverse instead of the Newton loop over `forward`. Results change by less than 1e-9 degrees; points far outside the zone still give `None`.

## [0.5.1] - 2026-11-10

### Changed

- freemapper-course: the fit uses the UTM conversion from freemapper-georef; the private `tm` module is gone. Results stay the same.

## [0.5.0] - 2026-11-10

### Added

- freemapper-georef: new library (decision 0015). `Crs`, `LatLon`, `ProjectedPoint`, `BoundingBox` and
  `TileId` from freemapper, unchanged in names, behaviour and tests. Also `tm`, the suite's only UTM
  computation: Krüger series to n^6 on any ellipsoid with convergence and scale factor, and `utm_from_crs`
  for EPSG codes and PROJ texts. `Crs::utm_zone` and `Crs::transverse_mercator` tie the two together.
  freemapper-course is unchanged; freemapper-print switches `fit` to this library and then deletes its `tm`.

## [0.4.2] - 2026-11-10

### Fixed

- freemapper-course: Purple Pen 4.0 loaded a `.ppen` from the writer and crashed right after, because the
  finish had no description symbol. After loading, Purple Pen opens the All Controls view and looks up the
  symbol of every finish, crossing point and map issue point there. Without one, `SymbolDB` throws an
  `ArgumentNullException`. `write_ppen` now writes `14.3` for a finish without a symbol, `13.3` for a
  crossing point and `13.6` for a map issue point, the symbols Purple Pen gives a new control. A symbol the
  event holds always stays. `write_ppen_patch` keeps the base file's symbol when the event gives none, and
  adds the missing symbol also to controls the event does not mention, so Purple Pen opens a file written by
  0.4.1 again after the next patch. The writer also refuses what Purple Pen fails on after the load: a finish
  symbol other than `14.1` to `14.3`, a crossing point symbol other than `13.3` and `13.4`, any symbol but
  `13.6` at a map issue point, and a combination symbol such as `10.1` in column C or G. The test against
  Purple Pen's loader now also checks the symbols against Purple Pen's symbol table, per column and
  description standard, and that every reference between controls, course-controls, legs, courses and
  special objects resolves.

## [0.4.1] - 2026-11-10

### Fixed

- freemapper-course: Purple Pen 4.0 refused a `.ppen` from the writer as soon as a course had climb, length
  or a print scale. The course's `<options>` lacked `description-kind`, which Purple Pen reads without a
  default. `write_ppen` now writes it in every `<options>`, as `symbols`, Purple Pen's value for a new course.
  `write_ppen_patch` keeps the base file's value and adds one where it is missing, also when nothing else in
  the course changed, so Purple Pen loads a file written by 0.4.0 again after the next patch. A new test
  checks the writer's output against the attributes, child elements and values without which Purple Pen's
  `EventDB.Load` refuses a file.

## [0.4.0] - 2026-11-10

### Changed

- freemapper-course: every variant of `Special` has a new first field `id: Option<u32>`, and `CourseSource`
  has the field `item_scaling: Option<ItemScaling>`. Apps that build `Special` variants or `CourseSource`, or
  destructure them without `..`, add `id: None` and `item_scaling: None`; code that destructures `Special`
  with `..` needs no change. For freemapper-print this means literals gain `id: None` and
  `item_scaling: None`. The reader also refuses a `special-object/@id` with a bad entity now, where it used to
  ignore it. The library therefore moves to 0.4.0.

### Added

- freemapper-course: `Special::id` returns the id from `special-object/@id` of the `.ppen` (`None` for an id
  outside `u32`), and `Special::courses` returns the course filter. `ItemScaling` (so far private to the
  reader) is public, `CourseSource::item_scaling` holds the file's setting (`None` for IOF XML), and
  `course_obj_ratio` computes the course object ratio from scaling, map scale and print scale. The reader
  calls the same function. freemapper-courseplan's `.ppen` writer needs this.
- freemapper-course: `write_ppen` writes an event as a new `.ppen` file, laid out as Purple Pen writes it
  (module `ppen::write`). `ScratchOptions` sets the map (`PpenMap`), the map and description standards
  (`MapStandard`, `DescriptionStandard`), the language of the descriptions and the line end (`LineEnding`,
  default CRLF, which Purple Pen writes on Windows). The result `Written` holds the file text, the id each
  object got (`AssignedIds`) and notes (`WriteNote`). Objects keep their ids; a missing or repeated id becomes
  the largest id of its store plus one. The writer checks the event against the reader's limits first and
  refuses with `PpenWriteError` what Purple Pen cannot store, for example two courses that draw the same leg
  differently. Decision 0014.
- freemapper-course: `write_ppen_patch` writes an event into an existing `.ppen`, the base file. The patch
  matches controls and courses by code or name. It uses the event's ids only if `PatchOptions::ids_from_base`
  says they come from this base file, as with the file a course plan is linked to; then a renamed course or a
  control with a new code stays the same object. By default it ignores every id, so an event read from another
  file cannot take over objects through ids that happen to coincide. An object with no changed field keeps its
  bytes, so patching a file with the event the reader read from it gives back that file. Changed fields are
  written anew, and attributes and elements the writer does not know stay where they are. Only what
  `Deletions` in `PatchOptions` names by id is deleted; `Written::kept` lists the objects of the base file the
  event does not mention. The patch refuses to change a leg or circle gaps that a course outside the event
  also draws. Partial flagging whose point is no longer a bend of the leg is dropped and reported as
  `WriteNote::PartialFlaggingDropped`. Known limits: the patch does not check the branches of a kept forked
  course, crossing points always get orientation 0, and `options` is left out without a print scale, climb
  and length. Decision 0014.

## [0.3.0] - 2026-11-10

### Added

- freemapper-omap: map model and reader for OpenOrienteering Mapper maps (`.omap`, `.xmap`), with the
  embedded symbol sets ISSprOM 2019 and school map 2019 and the sheet symbols 991–994. Moved from
  freemapper-print (commit `918cec2`) with the same paths, the same behaviour and the same `OmapError` texts,
  including the nesting limit `MAX_XML_DEPTH`. `too_deep`, `symbol_set::attribute` and
  `SymbolSet::without_codes` are public now, because freemapper-print's renderer and tests need them.
  Decision 0012.
- freemapper-course: course model, readers for Purple Pen (`.ppen`) and IOF XML 3.0, fitting a course file to
  the map, and control number placement. Moved from freemapper-print (commit `918cec2`, modules `course/` and
  `placement/`) with the same paths, the same behaviour, the same reader limits and the same `CourseError` and
  `FitError` texts. New are `Control::id` and `Course::id`, holding the ids from the `.ppen` (`None` for IOF
  XML), and `placement_from_offset` and `offset_from_placement`, which turn a number offset into a number
  placement and back. The parts of `xml` that freemapper-print's description symbol reader needs are public
  now. Code that builds `Control` or `Course` itself adds `id: None`. The fit sits behind the feature `fit`
  (on by default); without it the crate builds without `freemapper-omap`. Decision 0013.

## [0.2.0] - 2026-11-09

### Added

- freemapper-rules: rule profiles for checks as TOML files, read and merged into a rule set. The app describes
  in a `Schema` which rule keys, value names, units, tables and filters exist. Moved from
  freemapper-courseplan 0.4.0 with the same file format, the same merge and the same `RulesError` texts. From
  freemapper-print come value names per key, range checks of numbers by unit, keys that take no filter, the
  app's own checks for tables and values, and `RuleSet::pick`, which stops with the new error `Ambiguous` when
  more than one rule matches. Filters are now named by their field (`map_kinds`, `disciplines`, `print_scales`) instead of
  being fixed fields of a rule. A rule that cites the program's own proposals needs a note. Decision 0011.

### Changed

- freemapper-text 0.2.0 no longer has the trait `Localize`. This breaks code written for 0.1.0: an app that
  imports it defines the trait itself, as freemapper-courseplan and freemapper-print already do.

### Removed

- freemapper-text: the trait `Localize`. No app could use it, because the orphan rule forbids implementing it
  for error types from a third crate. The apps keep their own trait; code that imports
  `freemapper_text::Localize` defines it itself (amendment to decision 0010).

## [0.1.0] - 2026-11-09

### Added

- Skeleton: workspace, CI on Linux, macOS and Windows, decisions 0001 to 0007.
- freemapper-text: program texts from Fluent catalogs. The app brings its own `.ftl` files; the library detects
  the language (`--lang`, `FREEMAPPER_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANG`), looks texts up with a fallback
  to English and checks catalogs with `Catalog::problems`. Moved from freemapper-courseplan 0.4.0 with the
  same behaviour; decision 0010.
- freemapper-fs: writes, copies and removals inside the project folder that never follow a link. Each file is
  written as a new partial file and then renamed over the target, so a link at the target is replaced and its
  target stays untouched. A path whose folder leads out of the project folder through a link is refused. Copies
  read only files of the project itself. Moved from freemapper 0.6.2 with the same behaviour, except that the
  error texts name no app and `remove_stale_parts_inside` returns a refused folder as an error instead of
  printing a warning itself. Decisions 0008 and 0009 come along (formerly freemapper 0059 and 0060).
