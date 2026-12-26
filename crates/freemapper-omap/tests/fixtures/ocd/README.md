# OCAD fixtures

`sprint.ocd` and `school.ocd` are OCAD 12 files written by freemapper's own `.ocd` writer
(`crates/freemapper/src/ocd`), and `sprint.omap` and `school.omap` are the maps they were written from, in
the same run. `sprint` and `school` are our own maps: the test project "Clara-Zetkin-Schule" of freemapper's offline tests
(sprint at 1:4000, schoolyard at 1:1000), with test data and no downloaded map data. The embedded symbol set is
ISSprOM 2019 or the school map 2019 from OpenOrienteering Mapper (GPL-3.0). Licence of the fixtures:
AGPL-3.0-or-later, the Mapper parts keep GPL-3.0.

Source: freemapper commit `1f03531b46dd6bc09e4733516ee95050ec46b420` (2026-12-04, `main`), generated 2026-12-06.

The writer report of the run: `sprint` 20 objects written, `school` 28, `skipped = 0` and `dropped_parts = 0`
for both. The `.omap` of a project holds two groups of objects that are freemapper's own and no map content: the
walkable-area fill (symbol 990, part "base", sprint only) and the information block (title, scale bar, credit
lines; symbols 991 to 994, part "peripheral information"). The writer writes them under the numbers 990000 to
994000. The reader recognises them by number, object type and symbol name. It reads the fill as the base area, leaves
the information block out and counts that in `ocd_sheet_objects_ignored`; `ocd_roundtrip.rs` excludes the part
"peripheral information" from the comparison and checks the count (13 in both).

The credit lines in these files ("(c) OpenStreetMap contributors, ODbL" and "(c) GeoBasis-DE/LGB 2026,
dl-de/by-2-0") are the writer's default text for a sheet. The objects are synthetic test data, so the lines
credit no data that these files contain.

## shapes.omap and shapes.ocd

The two project maps have no area with a hole, no curve and no rotated point. `shapes.omap` is a small hand-made
map for that, written with freemapper's own `.omap` writer from objects built in code: an area with one hole, a
line with one Bezier curve and a corner (dash) point, a knoll rotated by 40 degrees, and the text of three
alignments (left, centre, right). `shapes.ocd` is the writer's `.ocd` of the same document. The map notes say
that it is synthetic. The `<symbols>` of `shapes.omap` were cut by hand to the four symbols the objects use (109, 413, 506, 704), with their ids unchanged and nothing else touched, which takes the file from 265 KB to 14 KB; the writer's own output carries the whole set. Same freemapper commit, same georeferencing as `sprint`; the test source is the second one
below.

What the writer does not carry, and so what `ocd_roundtrip.rs` does not compare:

- Corner and dash points: the writer writes no corner bit, so the dash flag on the line is lost. The point is in
  the fixture for a later writer; today it adds nothing to the comparison.
- Text rotation: the writer writes every text at angle 0. The reader's text rotation is tested with hand-built
  records in `ocd/objects.rs`.
- Text alignment other than left: see the next item. The decode of centre and right is tested with
  hand-built records in `ocd/objects.rs`.
- A second and third alignment of one text code: the writer gives them the next free numbers (704001, 704002),
  which the reader does not map back here, because `shapes.ocd` has none of freemapper's sheet symbols. The two texts drop with `ocd_symbol_unmapped`, and the test checks both
  that and the note (ADR 0051).

## Command

A throwaway test, appended to the `tests` module of `crates/freemapper/src/project.rs` in a scratch copy of the
checkout (the freemapper repository itself stays untouched), built with `CARGO_TARGET_DIR` in a scratch folder:

```rust
#[test]
#[ignore = "writes OCAD fixtures for freemapper-core; run by hand"]
fn ocd_write_fixtures() {
    let out = PathBuf::from(std::env::var_os("OCD_OUT").unwrap());
    for (kind, name) in [(MapKind::Schoolyard, "school"), (MapKind::Sprint, "sprint")] {
        let fetcher = MapFetcher::default();
        let (dir, _c) = match kind {
            MapKind::Schoolyard => derived_school(&fetcher),
            MapKind::Sprint => sprint_with_ways(&fetcher),
            MapKind::Forest => unreachable!(),
        };
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.title = Some("Clara-Zetkin-Schule".to_string());
        project.save(dir.path()).unwrap();
        let docs = starter_documents(dir.path()).unwrap();
        let omap = export_starter_project_from(dir.path(), &docs, false).unwrap();
        let outcome = export_ocad_from(dir.path(), &docs, true).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::copy(&omap, out.join(format!("{name}.omap"))).unwrap();
        std::fs::copy(&outcome.map, out.join(format!("{name}.ocd"))).unwrap();
    }
}
```

```sh
OCD_OUT=<folder> cargo test -p freemapper --lib ocd_write_fixtures -- --ignored --nocapture
```

and for `shapes`, in the same place:

```rust
#[test]
#[ignore = "writes the hand-made OCAD fixture for freemapper-core; run by hand"]
fn ocd_write_shapes_fixture() {
    use crate::omap::closed_ring;
    use crate::omap::coord::{FLAG_CURVE_START, FLAG_DASH};
    let out = PathBuf::from(std::env::var_os("OCD_OUT").unwrap());
    let fetcher = MapFetcher::default();
    let (dir, _c) = sprint_with_ways(&fetcher);
    let docs = starter_documents(dir.path()).unwrap();
    let mut doc = docs.map.clone();
    let set = doc.symbol_set.clone();
    let id = |code: &str| set.id_for_code(code).unwrap();
    let path = |code: &str, coords: Vec<MapCoord>| MapObject {
        symbol_id: id(code),
        kind: MapObjectKind::Path,
        coords,
        tags: Vec::new(),
    };
    let mut area = closed_ring(&[(0, 0), (20_000, 0), (20_000, 20_000), (0, 20_000)]);
    area.extend(closed_ring(&[(5_000, 5_000), (15_000, 5_000), (15_000, 15_000)]));
    let mut curve = vec![
        MapCoord::new(30_000, 0),
        MapCoord::new(33_000, 8_000),
        MapCoord::new(37_000, 8_000),
        MapCoord::new(40_000, 0),
        MapCoord::new(45_000, 5_000),
        MapCoord::new(50_000, 0),
    ];
    curve[0].flags = FLAG_CURVE_START;
    curve[4].flags = FLAG_DASH;
    let rotated_knoll = MapObject {
        symbol_id: id("109"),
        kind: MapObjectKind::Point { rotation_rad: 40f64.to_radians() },
        coords: vec![MapCoord::new(60_000, 10_000)],
        tags: Vec::new(),
    };
    let text = |h_align: u8, at: i32, text: &str| MapObject {
        symbol_id: id("704"),
        kind: MapObjectKind::Text { text: text.to_string(), h_align, v_align: 0 },
        coords: vec![MapCoord::new(at, 30_000)],
        tags: Vec::new(),
    };
    doc.notes = "Hand-made test map of freemapper-core (synthetic, no map data)".into();
    doc.parts = vec![MapPart {
        name: "default part".into(),
        objects: vec![
            path("413", area),
            path("506", curve),
            rotated_knoll,
            text(0, 0, "12"),
            text(1, 30_000, "34"),
            text(2, 60_000, "56"),
        ],
    }];
    std::fs::create_dir_all(&out).unwrap();
    let mut omap = Vec::new();
    write_map(&doc, &mut omap, XmlFormat::Compact).unwrap();
    std::fs::write(out.join("shapes.omap"), omap).unwrap();
    let (bytes, _report) = map_to_ocd(&doc, MapKind::Sprint, &[]).unwrap();
    std::fs::write(out.join("shapes.ocd"), bytes).unwrap();
}
```

The maps name templates (`templates/...`) that are not shipped; the `.ocd` files list background maps the reader
ignores (`ocd_template_ignored`).
