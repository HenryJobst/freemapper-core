# OCAD fixtures

`sprint.ocd` and `school.ocd` are OCAD 12 files written by freemapper's own `.ocd` writer
(`crates/freemapper/src/ocd`), and `sprint.omap` and `school.omap` are the maps they were written from, in
the same run. They are our own maps: the test project "Clara-Zetkin-Schule" of freemapper's offline tests
(sprint at 1:4000, schoolyard at 1:1000), with test data and no downloaded map data. The embedded symbol set is
ISSprOM 2019 or the school map 2019 from OpenOrienteering Mapper (GPL-3.0). Licence of the fixtures:
AGPL-3.0-or-later, the Mapper parts keep GPL-3.0.

Source: freemapper commit `1f03531b46dd6bc09e4733516ee95050ec46b420` (2026-12-04, `main`), generated 2026-12-06.

The writer report of the run: `sprint` 20 objects written, `school` 28, `skipped = 0` and `dropped_parts = 0` for
both. The sheet objects (the part "peripheral information", and for sprint the part "base") are written under
freemapper's private symbol numbers 990000 to 994000, which neither embedded set knows. The reader leaves them
out with `ocd_symbol_unmapped`, and `ocd_roundtrip.rs` excludes them from the comparison and counts them (sprint
14, school 13).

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

The maps name templates (`templates/...`) that are not shipped; the `.ocd` files list background maps the reader
ignores (`ocd_template_ignored`).
