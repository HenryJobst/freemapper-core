// SPDX-License-Identifier: AGPL-3.0-or-later

//! `read_map_file` reads OCAD files by their magic, and the `.ocd` that freemapper's writer makes
//! from a map reads back as the `.omap` it came from. The fixtures are in `tests/fixtures/ocd/`
//! (README there: source, command, licence).

use std::path::{Path, PathBuf};

use freemapper_omap::coord::{FLAG_CLOSE, FLAG_CURVE_START, FLAG_DASH, FLAG_HOLE};
use freemapper_omap::read::read_map_file;
use freemapper_omap::{MapDocument, MapObjectKind, OmapError};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/ocd")
        .join(name)
}

/// The part of the `.omap` that holds freemapper's own sheet symbols: the title, scale bar and
/// credits ("peripheral information"). The writer puts them in the `.ocd` under its numbers 991000 to
/// 994000, and the reader recognises them by
/// number, object type and symbol name, leaves them out and counts them in one Info note
/// (`ocd_sheet_objects_ignored`) instead of calling them unmapped. They are excluded from the
/// comparison and counted: per fixture the number of objects in this part, taken when the fixtures
/// were generated (README next to them), and the note must say exactly that many. The writer's own
/// report counted `skipped = 0`, so nothing else is missing.
const SHEET_PART: &str = "peripheral information";
const SHEET_OBJECTS: [(&str, usize); 3] = [("sprint", 13), ("school", 13), ("shapes", 0)];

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
    /// Point rotation in tenths of a degree [0, 3600), or text alignment as
    /// `h_align * 10 + v_align`.
    extra: Option<i32>,
}

fn shapes(doc: &MapDocument) -> Vec<Shape> {
    // The writer writes no corner or dash points, so FLAG_DASH is not compared (README).
    const KEPT: u8 = FLAG_HOLE | FLAG_CLOSE | FLAG_CURVE_START;
    let mut out = Vec::new();
    for part in &doc.parts {
        for object in &part.objects {
            let code = doc
                .symbol_set
                .code_of(object.symbol_id)
                .unwrap_or("?")
                .to_string();
            let (class, text, extra) = match &object.kind {
                MapObjectKind::Point { rotation_rad } => (
                    "point",
                    None,
                    Some((rotation_rad.to_degrees().rem_euclid(360.0) * 10.0).round() as i32),
                ),
                MapObjectKind::Path => ("path", None, None),
                MapObjectKind::Text {
                    text,
                    h_align,
                    v_align,
                    ..
                } => (
                    "text",
                    Some(text.clone()),
                    Some(i32::from(*h_align) * 10 + i32::from(*v_align)),
                ),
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
                extra,
            });
        }
    }
    out
}

fn matches(a: &Shape, b: &Shape, tolerance: f64) -> bool {
    a.code == b.code
        && a.class == b.class
        && a.text == b.text
        && a.extra == b.extra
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
            .partition(|s| s.part == SHEET_PART);
        // The writer gives a second and third text alignment of a code the next free number
        // (704001, 704002). The shapes file has no sheet symbol, so the reader takes it for another
        // program's and drops the two with a note (ADR 0051).
        let (lost, rest): (Vec<Shape>, Vec<Shape>) = rest
            .into_iter()
            .partition(|s| s.class == "text" && s.extra.is_some_and(|a| a >= 10));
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
            .find(|n| n.code == freemapper_omap::ocd::OCD_SHEET_OBJECTS_IGNORED);
        if sheet_objects == 0 {
            assert!(ignored.is_none(), "{name}");
        } else {
            let ignored = ignored.expect("the sheet objects are noted");
            assert_eq!(ignored.count, sheet.len(), "{name}: sheet objects left out");
            assert_eq!(ignored.severity, freemapper_omap::ImportSeverity::Info);
        }
        let unmapped = ocd
            .import_notes
            .iter()
            .find(|n| n.code == freemapper_omap::ocd::OCD_SYMBOL_UNMAPPED);
        match unmapped {
            None => assert!(lost.is_empty(), "{name}: the shifted numbers are noted"),
            Some(n) => {
                assert_eq!(n.count, lost.len(), "{name}: {n:?}");
                assert_eq!(n.symbols, [704_001, 704_002], "{name}");
            }
        }
        assert!(
            ocd.import_notes
                .iter()
                .all(|n| n.code != freemapper_omap::ocd::OCD_MOSTLY_UNMAPPED),
            "{name}: {:?}",
            ocd.import_notes
        );
        let extra: Vec<_> = from_ocd.iter().flatten().collect();
        assert!(extra.is_empty(), "{name}: only in the .ocd: {extra:?}");
        assert!(rest.len() >= 4, "{name}: too few objects to prove anything");
        eprintln!(
            "{name}: {} objects equal, {} sheet objects and {} shifted-number texts excluded",
            rest.len(),
            sheet.len(),
            lost.len()
        );
    }
}

/// The base area of the sprint map keeps its part, its tag and its colour behind all others, so a page
/// builder treats it as in the `.omap`.
#[test]
fn the_base_area_reads_as_in_the_omap() {
    let base = |name: &str| {
        let doc = read_map_file(&fixture(name)).unwrap();
        let part = doc.parts.iter().find(|p| p.name == "base").cloned();
        let part = part.expect("a sprint map has a base area");
        let id = doc.symbol_set.id_for_code("990").unwrap();
        assert!(part.objects.iter().all(|o| o.symbol_id == id), "{name}");
        let tags: Vec<_> = part.objects.into_iter().map(|o| o.tags).collect();
        let colours = doc.symbol_set.colors_xml.matches("<color ").count();
        (tags, colours)
    };
    assert_eq!(base("sprint.ocd"), base("sprint.omap"));
}

/// `shapes.omap` is a hand-made map (written with freemapper's `.omap` writer, README next to it)
/// for what the two project maps lack: an area with a hole, a curve, a corner (dash) point, a
/// rotated point and texts of three alignments. The round trip above compares the hole, the close
/// and curve flags, the point rotation and the alignment of the left-aligned text. It does not
/// compare the dash point (the writer writes no corner bit) and not the centre and right texts
/// (they drop with `ocd_symbol_unmapped`, ADR 0051); the decode of those alignments is tested with
/// hand-built records in `ocd/objects.rs`. This test says the fixture really holds all of the
/// shapes, so a regenerated file cannot lose them unseen.
#[test]
fn the_shapes_fixture_holds_hole_curve_dash_point_rotation_and_three_alignments() {
    let omap = read_map_file(&fixture("shapes.omap")).unwrap();
    let all = shapes(&omap);
    let flags = |f: u8| {
        omap.parts
            .iter()
            .flat_map(|p| &p.objects)
            .flat_map(|o| &o.coords)
            .filter(|c| c.flags & f != 0)
            .count()
    };
    assert_eq!(
        flags(FLAG_HOLE),
        2,
        "the outer ring and the hole end with the hole flag"
    );
    assert_eq!(flags(FLAG_CURVE_START), 1);
    assert_eq!(flags(FLAG_DASH), 1);
    assert!(
        all.iter()
            .any(|s| s.class == "point" && s.extra == Some(400))
    );
    let mut aligns: Vec<_> = all
        .iter()
        .filter_map(|s| s.extra.filter(|_| s.class == "text"))
        .collect();
    aligns.sort_unstable();
    assert_eq!(aligns, [0, 10, 20]);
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
