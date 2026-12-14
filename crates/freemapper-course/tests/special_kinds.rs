// SPDX-License-Identifier: AGPL-3.0-or-later

//! The special objects of slice S3b: registration mark, optional crossing point, temporary construction,
//! image, descriptions, the text with its font and box, and the appearance of a line (ADR 0054). Read, write
//! from scratch and patch.

use freemapper_course::model::{
    CourseFilter, CourseNote, LineAppearance, LineKind, RawPoint, Special, SpecialColor, TextStyle,
};
use freemapper_course::{
    Deletions, DescriptionStandard, LineEnding, MapStandard, PatchOptions, PpenMap, PpenWriteError,
    RawEvent, ScratchOptions, read_ppen, write_ppen, write_ppen_patch,
};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/courses/ppen/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

fn pt(x: f64, y: f64) -> RawPoint {
    RawPoint { x_mm: x, y_mm: y }
}

fn all() -> CourseFilter {
    CourseFilter::All
}

/// The special objects of the tests, as Purple Pen writes them (CRLF, two spaces).
const SPECIALS: &str = r#"  <special-object id="20" kind="registration-mark">
    <location x="10" y="20" />
    <courses all="true" />
  </special-object>
  <special-object id="21" kind="optional-crossing-point" orientation="30" stretch="1.5">
    <location x="11" y="21" />
    <courses all="true" />
  </special-object>
  <special-object id="22" kind="temporary-construction">
    <location x="30" y="30" />
    <location x="40" y="30" />
    <location x="40" y="40" />
    <courses all="true" />
  </special-object>
  <special-object id="23" kind="text">
    <text>Hello</text>
    <font name="Verdana" bold="true" italic="false" height="4.5" />
    <appearance color="black" />
    <location x="100" y="100" />
    <location x="125" y="92" />
    <courses all="true" />
  </special-object>
  <special-object id="24" kind="text">
    <text>Fits</text>
    <font name="Arial" bold="false" italic="true" />
    <location x="50" y="60" />
    <location x="70" y="54" />
    <courses all="true" />
  </special-object>
  <special-object id="25" kind="line">
    <appearance line-kind="double" color="purple" line-width="0.6" gap-size="0.2" />
    <location x="90" y="40" />
    <location x="115.5" y="48.25" />
    <courses all="true" />
  </special-object>
  <special-object id="26" kind="image">
    <image-data format="png">AAECAw==</image-data>
    <location x="60" y="80" />
    <location x="80" y="60" />
    <courses all="true" />
  </special-object>
  <special-object id="27" kind="descriptions">
    <appearance columns="2" />
    <location x="118.2" y="-1.5" />
    <location x="124.1" y="-1.5" />
    <courses all="true" />
  </special-object>
  <special-object id="28" kind="rectangle">
    <location x="1" y="2" />
    <location x="3" y="4" />
    <courses all="true" />
  </special-object>
"#;

/// Lincoln Park with the special objects of [`SPECIALS`] after its last object.
fn base() -> String {
    let t = fixture("lincoln-park.ppen");
    t.replace(
        "</course-scribe-event>",
        &format!("{}</course-scribe-event>", SPECIALS.replace('\n', "\r\n")),
    )
}

fn special(ev: &RawEvent, id: u32) -> &Special<RawPoint> {
    ev.specials
        .iter()
        .find(|s| s.id() == Some(id))
        .unwrap_or_else(|| panic!("no special {id}"))
}

fn scratch_options() -> ScratchOptions {
    ScratchOptions {
        map: PpenMap::None,
        map_standard: MapStandard::Isom2000,
        description_standard: DescriptionStandard::Iof2004,
        description_lang: "en".into(),
        line_ending: LineEnding::Lf,
    }
}

/// Lincoln Park read with the English description standard of its file, written from scratch with `specials`.
fn scratch_with(specials: Vec<Special<RawPoint>>) -> Result<String, PpenWriteError> {
    let mut ev = read_ppen(fixture("lincoln-park.ppen").as_bytes()).unwrap();
    ev.specials = specials;
    write_ppen(&ev, &scratch_options()).map(|w| w.text)
}

fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

// --- Read ----------------------------------------------------------------------------------------------

#[test]
fn reads_the_new_kinds() {
    let ev = read_ppen(base().as_bytes()).unwrap();
    assert_eq!(
        special(&ev, 20),
        &Special::RegistrationMark {
            id: Some(20),
            pt: pt(10.0, 20.0),
            courses: all()
        }
    );
    assert_eq!(
        special(&ev, 21),
        &Special::OptionalCrossing {
            id: Some(21),
            pt: pt(11.0, 21.0),
            orientation_deg: 30.0,
            stretch: Some(1.5),
            courses: all()
        }
    );
    assert_eq!(
        special(&ev, 22),
        &Special::TemporaryConstruction {
            id: Some(22),
            rings: vec![vec![pt(30.0, 30.0), pt(40.0, 30.0), pt(40.0, 40.0)]],
            courses: all()
        }
    );
    assert_eq!(
        special(&ev, 26),
        &Special::Image {
            id: Some(26),
            from: pt(60.0, 80.0),
            to: pt(80.0, 60.0),
            format: "png".into(),
            data_base64: "AAECAw==".into(),
            courses: all()
        }
    );
    assert_eq!(
        special(&ev, 27),
        &Special::Descriptions {
            id: Some(27),
            from: pt(118.2, -1.5),
            to: pt(124.1, -1.5),
            columns: Some(2),
            courses: all()
        }
    );
}

#[test]
fn reads_text_font_box_and_colour() {
    let ev = read_ppen(base().as_bytes()).unwrap();
    assert_eq!(
        special(&ev, 23),
        &Special::Text {
            id: Some(23),
            pt: pt(100.0, 100.0),
            text: "Hello".into(),
            size_mm: 4.5,
            courses: all(),
            style: TextStyle {
                font: "Verdana".into(),
                bold: true,
                italic: false,
                auto_size: false,
                box_mm: Some((25.0, 8.0)),
                color: Some(SpecialColor::Black),
            }
        }
    );
    // No font height: the box height is the size, and Purple Pen fits the text into the box.
    assert_eq!(
        special(&ev, 24),
        &Special::Text {
            id: Some(24),
            pt: pt(50.0, 60.0),
            text: "Fits".into(),
            size_mm: 6.0,
            courses: all(),
            style: TextStyle {
                font: "Arial".into(),
                bold: false,
                italic: true,
                auto_size: true,
                box_mm: Some((20.0, 6.0)),
                color: None,
            }
        }
    );
}

#[test]
fn reads_the_appearance_of_a_line() {
    let ev = read_ppen(base().as_bytes()).unwrap();
    let Special::Line { appearance, .. } = special(&ev, 25) else {
        panic!("line")
    };
    assert_eq!(
        *appearance,
        Some(LineAppearance {
            kind: LineKind::Double,
            color: SpecialColor::Purple,
            width_mm: 0.6,
            gap_mm: Some(0.2),
            dash_mm: None,
        })
    );
    let xml = base().replace(
        "color=\"purple\" line-width=\"0.6\"",
        "color=\"0.1,0.2,0.3,0.4\" line-width=\"0.6\"",
    );
    let ev = read_ppen(xml.as_bytes()).unwrap();
    let Special::Line { appearance, .. } = special(&ev, 25) else {
        panic!("line")
    };
    assert_eq!(
        appearance.unwrap().color,
        SpecialColor::Cmyk {
            c: 0.1,
            m: 0.2,
            y: 0.3,
            k: 0.4
        }
    );
}

#[test]
fn the_new_kinds_are_not_unknown_any_more() {
    let ev = read_ppen(base().as_bytes()).unwrap();
    let unknown: Vec<&str> = ev
        .notes
        .iter()
        .filter_map(|n| match n {
            CourseNote::UnknownElement(s) if s.starts_with("special:") => Some(s.as_str()),
            _ => None,
        })
        .collect();
    // Only the rectangle, which the model still has no variant for.
    assert_eq!(unknown, ["special:rectangle"]);
    assert!(!ev.notes.contains(&CourseNote::WhiteOutLaterInM4));
}

#[test]
fn an_image_or_descriptions_without_a_box_is_noted() {
    let xml = base().replace("    <location x=\"80\" y=\"60\" />\r\n", "");
    let ev = read_ppen(xml.as_bytes()).unwrap();
    assert!(ev.specials.iter().all(|s| s.id() != Some(26)));
    assert!(ev.notes.contains(&CourseNote::UnknownElement(
        "special:image without a box".into()
    )));
}

// --- Write from scratch ---------------------------------------------------------------------------------

#[test]
fn scratch_writes_each_new_kind() {
    let text = scratch_with(vec![
        Special::RegistrationMark {
            id: None,
            pt: pt(10.0, 20.0),
            courses: all(),
        },
        Special::OptionalCrossing {
            id: None,
            pt: pt(11.0, 21.0),
            orientation_deg: 30.0,
            stretch: Some(1.5),
            courses: all(),
        },
        Special::TemporaryConstruction {
            id: None,
            rings: vec![vec![pt(30.0, 30.0), pt(40.0, 30.0), pt(40.0, 40.0)]],
            courses: all(),
        },
        Special::Image {
            id: None,
            from: pt(60.0, 80.0),
            to: pt(80.0, 60.0),
            format: "png".into(),
            data_base64: "AAECAw==".into(),
            courses: all(),
        },
        Special::Descriptions {
            id: None,
            from: pt(118.2, -1.5),
            to: pt(124.1, -1.5),
            columns: Some(2),
            courses: all(),
        },
    ])
    .unwrap();
    let t = lf(&text);
    for want in [
        "<special-object id=\"1\" kind=\"registration-mark\">\n    <location x=\"10\" y=\"20\" />\n    <courses all=\"true\" />\n  </special-object>\n",
        "<special-object id=\"2\" kind=\"optional-crossing-point\" orientation=\"30\" stretch=\"1.5\">\n    <location x=\"11\" y=\"21\" />\n",
        "<special-object id=\"3\" kind=\"temporary-construction\">\n    <location x=\"30\" y=\"30\" />\n    <location x=\"40\" y=\"30\" />\n    <location x=\"40\" y=\"40\" />\n",
        "<special-object id=\"4\" kind=\"image\">\n    <image-data format=\"png\">AAECAw==</image-data>\n    <location x=\"60\" y=\"80\" />\n    <location x=\"80\" y=\"60\" />\n",
        "<special-object id=\"5\" kind=\"descriptions\">\n    <appearance columns=\"2\" />\n    <location x=\"118.2\" y=\"-1.5\" />\n    <location x=\"124.1\" y=\"-1.5\" />\n",
    ] {
        assert!(t.contains(want), "{want}\n{t}");
    }
    // And they read back as they were.
    let ev = read_ppen(text.as_bytes()).unwrap();
    assert_eq!(ev.specials.len(), 5);
    assert!(
        matches!(ev.specials[3], Special::Image { ref data_base64, .. } if data_base64 == "AAECAw==")
    );
    assert!(
        matches!(ev.specials[1], Special::OptionalCrossing { orientation_deg, .. } if orientation_deg == 30.0)
    );
}

#[test]
fn scratch_refuses_what_purple_pen_would_not_load() {
    let one = |s| scratch_with(vec![s]);
    // Purple Pen needs 2 corners; an area needs one ring of at least 2 points.
    assert!(matches!(
        one(Special::TemporaryConstruction {
            id: None,
            rings: vec![vec![pt(1.0, 1.0)]],
            courses: all()
        }),
        Err(PpenWriteError::Invalid(_))
    ));
    assert!(matches!(
        one(Special::TemporaryConstruction {
            id: None,
            rings: vec![
                vec![pt(1.0, 1.0), pt(2.0, 2.0)],
                vec![pt(1.0, 1.0), pt(2.0, 2.0)]
            ],
            courses: all()
        }),
        Err(PpenWriteError::Unsupported(_))
    ));
    assert!(matches!(
        one(Special::Image {
            id: None,
            from: pt(1.0, 1.0),
            to: pt(2.0, 2.0),
            format: "png".into(),
            data_base64: "not base64!".into(),
            courses: all()
        }),
        Err(PpenWriteError::Invalid(_))
    ));
    assert!(matches!(
        one(Special::OptionalCrossing {
            id: None,
            pt: pt(1.0, 1.0),
            orientation_deg: f64::NAN,
            stretch: None,
            courses: all()
        }),
        Err(PpenWriteError::Invalid(_))
    ));
}

#[test]
fn scratch_writes_a_text_with_font_and_box() {
    let text = scratch_with(vec![Special::Text {
        id: None,
        pt: pt(100.0, 100.0),
        text: "Hello & <you>".into(),
        size_mm: 4.5,
        courses: all(),
        style: TextStyle {
            font: "Verdana".into(),
            bold: true,
            italic: false,
            auto_size: false,
            box_mm: Some((25.0, 8.0)),
            color: Some(SpecialColor::LowerPurple),
        },
    }])
    .unwrap();
    let t = lf(&text);
    let want = "<special-object id=\"1\" kind=\"text\">\n\
    \x20   <text>Hello &amp; &lt;you&gt;</text>\n\
    \x20   <font name=\"Verdana\" bold=\"true\" italic=\"false\" height=\"4.5\" />\n\
    \x20   <appearance color=\"lower-purple\" />\n\
    \x20   <location x=\"100\" y=\"100\" />\n\
    \x20   <location x=\"125\" y=\"92\" />\n\
    \x20   <courses all=\"true\" />\n";
    assert!(t.contains(want), "{t}");
    let ev = read_ppen(text.as_bytes()).unwrap();
    assert!(matches!(
        &ev.specials[0],
        Special::Text { text, size_mm, style, .. }
            if text == "Hello & <you>" && *size_mm == 4.5 && style.box_mm == Some((25.0, 8.0))
                && style.color == Some(SpecialColor::LowerPurple)
    ));
}

#[test]
fn scratch_works_out_the_box_of_a_text_that_has_none() {
    let text = scratch_with(vec![Special::Text {
        id: None,
        pt: pt(10.0, 50.0),
        text: "Water\nahead".into(),
        size_mm: 3.0,
        courses: all(),
        style: TextStyle::default(),
    }])
    .unwrap();
    let ev = read_ppen(text.as_bytes()).unwrap();
    let Special::Text {
        pt: p,
        size_mm,
        style,
        ..
    } = &ev.specials[0]
    else {
        panic!("text")
    };
    assert_eq!((p.x_mm, p.y_mm, *size_mm), (10.0, 50.0, 3.0));
    let (w, h) = style.box_mm.expect("a box was written");
    // Wide enough for the longer line and tall enough for two lines of 3 mm.
    assert!(w >= 5.0 * 3.0 * 0.5, "{w}");
    assert!(h >= 2.0 * 3.0, "{h}");
}

#[test]
fn scratch_writes_the_appearance_of_a_line() {
    let line = |appearance| Special::Line {
        id: None,
        path: vec![pt(2.0, 1.0), pt(8.0, 9.0)],
        courses: all(),
        appearance,
    };
    let text = scratch_with(vec![
        line(Some(LineAppearance {
            kind: LineKind::Dashed,
            color: SpecialColor::Cmyk {
                c: 0.0,
                m: 1.0,
                y: 1.0,
                k: 0.0,
            },
            width_mm: 0.6,
            gap_mm: Some(0.4),
            dash_mm: Some(1.5),
        })),
        line(None),
    ])
    .unwrap();
    let t = lf(&text);
    assert!(
        t.contains("<appearance line-kind=\"dashed\" color=\"0,1,1,0\" line-width=\"0.6\" gap-size=\"0.4\" dash-size=\"1.5\" />"),
        "{t}"
    );
    // A line without one keeps the look Purple Pen gives a new line.
    assert!(
        t.contains("<appearance line-kind=\"single\" color=\"purple\" line-width=\"0.35\" />"),
        "{t}"
    );
    let ev = read_ppen(text.as_bytes()).unwrap();
    let Special::Line { appearance, .. } = &ev.specials[0] else {
        panic!("line")
    };
    assert_eq!(appearance.unwrap().dash_mm, Some(1.5));
}

#[test]
fn what_the_reader_gives_the_scratch_writer_writes_back() {
    let ev = read_ppen(base().as_bytes()).unwrap();
    // The rectangle is not in the model, so it is not written.
    let text = write_ppen(&ev, &scratch_options()).unwrap().text;
    let again = read_ppen(text.as_bytes()).unwrap();
    assert_eq!(ev.specials.len(), 8);
    assert_eq!(again.specials.len(), 8);
    for (a, b) in ev.specials.iter().zip(&again.specials) {
        assert_eq!(
            a.clone().map_points(|p| (p.x_mm as f32, p.y_mm as f32)),
            b.clone().map_points(|p| (p.x_mm as f32, p.y_mm as f32))
        );
    }
}

// --- Patch ------------------------------------------------------------------------------------------------

fn own_ids() -> PatchOptions {
    PatchOptions {
        ids_from_base: true,
        ..PatchOptions::default()
    }
}

fn patch(base: &str, ev: &RawEvent) -> String {
    write_ppen_patch(base.as_bytes(), ev, &own_ids())
        .unwrap_or_else(|e| panic!("{e}"))
        .text
}

/// The lines of `a` and `b` that differ, as (line of `a`, line of `b`).
fn changed_lines(a: &str, b: &str) -> Vec<(String, String)> {
    let (la, lb): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    assert_eq!(la.len(), lb.len(), "line count\n{a}\n---\n{b}");
    la.into_iter()
        .zip(lb)
        .filter(|(x, y)| x != y)
        .map(|(x, y)| (x.trim().to_string(), y.trim().to_string()))
        .collect()
}

#[test]
fn a_patch_with_the_event_read_from_the_base_changes_no_byte() {
    let b = base();
    let ev = read_ppen(b.as_bytes()).unwrap();
    assert_eq!(patch(&b, &ev), b);
}

#[test]
fn moving_a_registration_mark_changes_its_location_only() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::RegistrationMark { pt: p, .. } = s {
            *p = pt(12.0, 22.0);
        }
    }
    let out = patch(&b, &ev);
    assert_eq!(
        changed_lines(&b, &out),
        [(
            "<location x=\"10\" y=\"20\" />".to_string(),
            "<location x=\"12\" y=\"22\" />".to_string()
        )]
    );
}

#[test]
fn turning_an_optional_crossing_changes_its_orientation_only() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::OptionalCrossing {
            orientation_deg, ..
        } = s
        {
            *orientation_deg = 45.0;
        }
    }
    let out = patch(&b, &ev);
    assert_eq!(
        changed_lines(&b, &out),
        [(
            "<special-object id=\"21\" kind=\"optional-crossing-point\" orientation=\"30\" stretch=\"1.5\">".to_string(),
            "<special-object id=\"21\" kind=\"optional-crossing-point\" orientation=\"45\" stretch=\"1.5\">".to_string()
        )]
    );
}

#[test]
fn editing_a_text_changes_its_text_and_leaves_box_and_font() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::Text {
            id: Some(23), text, ..
        } = s
        {
            *text = "Hallo".into();
        }
    }
    let out = patch(&b, &ev);
    assert_eq!(
        changed_lines(&b, &out),
        [(
            "<text>Hello</text>".to_string(),
            "<text>Hallo</text>".to_string()
        )]
    );
}

#[test]
fn restyling_a_text_changes_font_and_colour_lines_only() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::Text {
            id: Some(23),
            style,
            size_mm,
            ..
        } = s
        {
            style.font = "Arial".into();
            style.bold = false;
            style.color = Some(SpecialColor::Purple);
            *size_mm = 5.0;
        }
    }
    let out = patch(&b, &ev);
    assert_eq!(
        changed_lines(&b, &out),
        [
            (
                "<font name=\"Verdana\" bold=\"true\" italic=\"false\" height=\"4.5\" />"
                    .to_string(),
                "<font name=\"Arial\" bold=\"false\" italic=\"false\" height=\"5\" />".to_string()
            ),
            (
                "<appearance color=\"black\" />".to_string(),
                "<appearance color=\"purple\" />".to_string()
            )
        ]
    );
}

#[test]
fn a_text_without_a_box_keeps_the_box_of_the_file() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::Text { style, .. } = s {
            style.box_mm = None;
        }
    }
    assert_eq!(patch(&b, &ev), b);
}

#[test]
fn widening_a_line_changes_its_appearance_line_only() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::Line {
            appearance: Some(a),
            ..
        } = s
        {
            a.width_mm = 1.0;
        }
    }
    let out = patch(&b, &ev);
    assert_eq!(
        changed_lines(&b, &out),
        [(
            "<appearance line-kind=\"double\" color=\"purple\" line-width=\"0.6\" gap-size=\"0.2\" />".to_string(),
            "<appearance line-kind=\"double\" color=\"purple\" line-width=\"1\" gap-size=\"0.2\" />".to_string()
        )]
    );
}

#[test]
fn a_line_without_appearance_keeps_the_one_of_the_file() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        if let Special::Line { appearance, .. } = s {
            *appearance = None;
        }
    }
    assert_eq!(patch(&b, &ev), b);
}

#[test]
fn changing_image_data_and_columns_changes_those_lines_only() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    for s in &mut ev.specials {
        match s {
            Special::Image { data_base64, .. } => *data_base64 = "AAEC".into(),
            Special::Descriptions { columns, .. } => *columns = Some(3),
            _ => {}
        }
    }
    let out = patch(&b, &ev);
    assert_eq!(
        changed_lines(&b, &out),
        [
            (
                "<image-data format=\"png\">AAECAw==</image-data>".to_string(),
                "<image-data format=\"png\">AAEC</image-data>".to_string()
            ),
            (
                "<appearance columns=\"2\" />".to_string(),
                "<appearance columns=\"3\" />".to_string()
            )
        ]
    );
}

#[test]
fn a_new_text_is_added_to_a_patched_file() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    ev.specials.push(Special::Text {
        id: None,
        pt: pt(5.0, 5.0),
        text: "New".into(),
        size_mm: 3.0,
        courses: all(),
        style: TextStyle::default(),
    });
    let out = patch(&b, &ev);
    let again = read_ppen(out.as_bytes()).unwrap();
    assert_eq!(again.specials.len(), ev.specials.len());
    assert!(
        again
            .specials
            .iter()
            .any(|s| matches!(s, Special::Text { text, .. } if text == "New"))
    );
    // Everything before the new object is as it was.
    assert!(out.starts_with(&b[..b.find("</course-scribe-event>").unwrap()]));
}

#[test]
fn the_rectangle_the_model_does_not_hold_stays_in_the_patched_file() {
    let b = base();
    let mut ev = read_ppen(b.as_bytes()).unwrap();
    ev.specials
        .retain(|s| !matches!(s, Special::RegistrationMark { .. }));
    // Left out of the event, an object of the file is kept; only a deletion removes it.
    let kept = patch(&b, &ev);
    assert!(kept.contains("kind=\"rectangle\"") && kept.contains("registration-mark"));
    let gone = write_ppen_patch(
        b.as_bytes(),
        &ev,
        &PatchOptions {
            ids_from_base: true,
            delete: Deletions {
                specials: vec![20],
                ..Deletions::default()
            },
        },
    )
    .unwrap()
    .text;
    assert!(gone.contains("kind=\"rectangle\"") && !gone.contains("registration-mark"));
}
