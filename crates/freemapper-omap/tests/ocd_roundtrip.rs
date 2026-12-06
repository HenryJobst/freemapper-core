// SPDX-License-Identifier: AGPL-3.0-or-later

//! `read_map_file` reads OCAD files by their magic, and the `.ocd` that freemapper's writer makes
//! from a map reads back as the `.omap` it came from. The fixtures are in `tests/fixtures/ocd/`
//! (README there: source, command, licence).

use std::path::{Path, PathBuf};

use freemapper_omap::coord::{FLAG_CLOSE, FLAG_CURVE_START, FLAG_HOLE};
use freemapper_omap::read::read_map_file;
use freemapper_omap::{MapDocument, MapObjectKind, OmapError};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ocd")
        .join(name)
}

/// The parts of the `.omap` that hold freemapper's own sheet symbols: the walkable-area fill
/// (`base`, sprint only) and the title, scale bar and credits ("peripheral information"). The writer
/// puts them in the `.ocd` under its numbers 990000 to 994000, and the reader recognises them by
/// number, object type and symbol name, leaves them out and counts them in one Info note
/// (`ocd_sheet_objects_ignored`) instead of calling them unmapped. They are excluded from the
/// comparison and counted: per fixture the number of objects in these parts, taken when the fixtures
/// were generated (README next to them), and the note must say exactly that many. The writer's own
/// report counted `skipped = 0`, so nothing else is missing.
const SHEET_PARTS: [&str; 2] = ["base", "peripheral information"];
const SHEET_OBJECTS: [(&str, usize); 2] = [("sprint", 14), ("school", 13)];

/// Coordinates agree to the rounding of OCAD's 0.01 mm unit and of the paper-to-grid transform,
/// in 0.001 mm on paper.
const TOLERANCE_UNITS: f64 = 12.0;

/// A point in grid metres. The two formats keep paper coordinates against different references:
/// the writer rounds the OCAD origin to whole metres, turns the sheet by the grivation, and OCAD
/// has no combined scale factor, so a paper coordinate of the `.omap` is not the one of the
/// `.ocd`. The grid position is what must agree.
fn grid(doc: &MapDocument, x: i32, y: i32) -> (f64, f64) {
    let g = &doc.georef;
    let (east, north) = g.ref_projected.expect("both fixtures are georeferenced");
    let metres = f64::from(g.scale_denominator) / 1000.0 * g.combined_scale_factor;
    let dx = (f64::from(x) / 1000.0 - g.map_ref_mm.0) * metres;
    let dy = -(f64::from(y) / 1000.0 - g.map_ref_mm.1) * metres;
    let (sin, cos) = g.grivation_deg.to_radians().sin_cos();
    (east + dx * cos + dy * sin, north - dx * sin + dy * cos)
}

/// One object without colours or symbol ids: what must survive the round trip.
#[derive(Debug, Clone)]
struct Shape {
    part: String,
    code: String,
    class: &'static str,
    coords: Vec<(f64, f64, u8)>,
    text: Option<String>,
}

fn shapes(doc: &MapDocument) -> Vec<Shape> {
    const KEPT: u8 = FLAG_HOLE | FLAG_CLOSE | FLAG_CURVE_START;
    let mut out = Vec::new();
    for part in &doc.parts {
        for object in &part.objects {
            let code = doc
                .symbol_set
                .code_of(object.symbol_id)
                .unwrap_or("?")
                .to_string();
            let (class, text) = match &object.kind {
                MapObjectKind::Point { .. } => ("point", None),
                MapObjectKind::Path => ("path", None),
                MapObjectKind::Text { text, .. } => ("text", Some(text.clone())),
            };
            out.push(Shape {
                part: part.name.clone(),
                code,
                class,
                coords: object
                    .coords
                    .iter()
                    .map(|c| {
                        let (e, n) = grid(doc, c.x, c.y);
                        (e, n, c.flags & KEPT)
                    })
                    .collect(),
                text,
            });
        }
    }
    out
}

fn matches(a: &Shape, b: &Shape, tolerance: f64) -> bool {
    a.code == b.code
        && a.class == b.class
        && a.text == b.text
        && a.coords.len() == b.coords.len()
        && a.coords.iter().zip(&b.coords).all(|(p, q)| {
            (p.0 - q.0).abs() <= tolerance && (p.1 - q.1).abs() <= tolerance && p.2 == q.2
        })
}

#[test]
fn read_map_file_reads_ocd_by_magic() {
    let doc = read_map_file(&fixture("sprint.ocd")).unwrap();
    assert!(!doc.parts[0].objects.is_empty());
    assert_eq!(doc.georef.scale_denominator, 4000);
    assert!(doc.symbol_set.symbol_count() > 100);
}

#[test]
fn omap_named_ocd_and_ocd_named_omap_both_read() {
    let dir = tempfile::tempdir().unwrap();
    let lying_ocd = dir.path().join("really-an-omap.ocd");
    let lying_omap = dir.path().join("really-an-ocd.omap");
    std::fs::copy(fixture("sprint.omap"), &lying_ocd).unwrap();
    std::fs::copy(fixture("sprint.ocd"), &lying_omap).unwrap();
    let from_omap = read_map_file(&lying_ocd).unwrap();
    let from_ocd = read_map_file(&lying_omap).unwrap();
    assert!(from_omap.import_notes.is_empty());
    assert_eq!(from_omap.georef.scale_denominator, 4000);
    assert!(!from_ocd.parts[0].objects.is_empty());
    assert_eq!(from_ocd.georef.scale_denominator, 4000);
}

#[test]
fn a_file_that_is_neither_keeps_the_old_message() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old.omap");
    std::fs::write(&old, b"OMAP\x00\x01\x02\x03").unwrap();
    let Err(OmapError::Unsupported(text)) = read_map_file(&old) else {
        panic!("the old binary format is refused");
    };
    assert!(text.contains("old binary format of OpenOrienteering Mapper"));
    // Not OCAD, not XML: the XML error, never the container's own text.
    let junk = dir.path().join("junk.ocd");
    std::fs::write(&junk, [0xFF, 0xFE, 0x00, 0x01]).unwrap();
    let err = read_map_file(&junk).unwrap_err().to_string();
    assert!(!err.to_lowercase().contains("ocad"), "{err}");
}

#[test]
fn ocd_fixture_equals_omap_fixture() {
    for (name, sheet_objects) in SHEET_OBJECTS {
        let omap = read_map_file(&fixture(&format!("{name}.omap"))).unwrap();
        let ocd = read_map_file(&fixture(&format!("{name}.ocd"))).unwrap();
        assert_eq!(
            omap.georef.scale_denominator, ocd.georef.scale_denominator,
            "{name}: scale"
        );
        let (sheet, rest): (Vec<Shape>, Vec<Shape>) = shapes(&omap)
            .into_iter()
            .partition(|s| SHEET_PARTS.contains(&s.part.as_str()));
        assert_eq!(
            sheet.len(),
            sheet_objects,
            "{name}: objects the writer never gets"
        );
        let tolerance =
            TOLERANCE_UNITS / 1000.0 * f64::from(omap.georef.scale_denominator) / 1000.0;
        let mut from_ocd: Vec<Option<Shape>> = shapes(&ocd).into_iter().map(Some).collect();
        let missing: Vec<&Shape> = rest
            .iter()
            .filter(|shape| {
                let at = from_ocd
                    .iter()
                    .position(|o| o.as_ref().is_some_and(|o| matches(shape, o, tolerance)));
                at.map(|i| from_ocd[i] = None).is_none()
            })
            .collect();
        assert!(missing.is_empty(), "{name}: not in the .ocd: {missing:?}");
        let ignored = ocd
            .import_notes
            .iter()
            .find(|n| n.code == freemapper_omap::ocd::OCD_SHEET_OBJECTS_IGNORED)
            .expect("the sheet objects are noted");
        assert_eq!(ignored.count, sheet.len(), "{name}: sheet objects left out");
        assert_eq!(ignored.severity, freemapper_omap::ImportSeverity::Info);
        let codes: Vec<&str> = ocd.import_notes.iter().map(|n| n.code).collect();
        assert!(
            !codes.contains(&freemapper_omap::ocd::OCD_SYMBOL_UNMAPPED)
                && !codes.contains(&freemapper_omap::ocd::OCD_MOSTLY_UNMAPPED),
            "{name}: freemapper's own export raises no unmapped warning: {codes:?}"
        );
        let extra: Vec<_> = from_ocd.iter().flatten().collect();
        assert!(extra.is_empty(), "{name}: only in the .ocd: {extra:?}");
        assert!(rest.len() >= 5, "{name}: too few objects to prove anything");
        eprintln!(
            "{name}: {} objects equal, {} sheet objects excluded",
            rest.len(),
            sheet.len()
        );
    }
}

/// Reads the OCAD file named by `FREEMAPPER_PRINT_OCAD_LOCAL` and prints counts only: no
/// coordinates, texts or names, because the file is somebody's map and stays out of the repository.
#[test]
fn local_real_file() {
    let Some(path) = std::env::var_os("FREEMAPPER_PRINT_OCAD_LOCAL") else {
        eprintln!("FREEMAPPER_PRINT_OCAD_LOCAL is not set; the local OCAD file test is skipped");
        return;
    };
    let bytes = std::fs::read(Path::new(&path)).expect("the local file reads");
    assert!(
        freemapper_omap::ocd::is_ocd(&bytes),
        "FREEMAPPER_PRINT_OCAD_LOCAL does not name an OCAD file"
    );
    let doc = read_map_file(Path::new(&path)).expect("the local OCAD file reads");
    let mapped: usize = doc.parts.iter().map(|p| p.objects.len()).sum();
    assert!(mapped > 0, "no object mapped");
    let notes = doc
        .import_notes
        .iter()
        .map(|n| format!("{}={}", n.code, n.count))
        .collect::<Vec<_>>()
        .join(", ");
    eprintln!(
        "local OCAD file: {} parts, {mapped} objects mapped, scale 1:{}, notes by code: [{notes}]",
        doc.parts.len(),
        doc.georef.scale_denominator
    );
}
