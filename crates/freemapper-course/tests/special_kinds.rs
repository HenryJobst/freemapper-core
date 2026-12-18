// SPDX-License-Identifier: AGPL-3.0-or-later

//! The special objects of slice S3b: registration mark, optional crossing point, temporary construction,
//! image, descriptions, the text with its font and box, and the appearance of a line (ADR 0054). Read, write
//! from scratch and patch.

use freemapper_course::model::{
    CourseFilter, CourseNote, LineAppearance, LineKind, RawPoint, Special, SpecialColor, TextStyle,
};
use freemapper_course::{
    Deletions, DescriptionStandard, LineEnding, MapStandard, PatchOptions, PpenMap, PpenWriteError,
    RawEvent, ScratchOptions, SpecialStyles, read_ppen, read_ppen_styled, write_ppen_patch_styled,
    write_ppen_styled,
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
    <appearance line-kind="dashed" color="0,1,1,0" line-width="0.6" gap-size="0.4" dash-size="1.5" corner-radius="2" />
    <location x="1" y="2" />
    <location x="3" y="4" />
    <courses all="true" />
  </special-object>
  <special-object id="29" kind="ellipse">
    <location x="5" y="6" />
    <location x="9" y="8" />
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

/// The index of the special object with Purple Pen id `id` in the event's specials.
fn index_of(ev: &RawEvent, id: u32) -> usize {
    ev.specials
        .iter()
        .position(|s| s.id() == Some(id))
        .unwrap_or_else(|| panic!("no special {id}"))
}

fn read_styled(text: &str) -> (RawEvent, SpecialStyles) {
    read_ppen_styled(text.as_bytes()).unwrap()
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
    scratch_styled(specials, SpecialStyles::default())
}

fn scratch_styled(
    specials: Vec<Special<RawPoint>>,
    styles: SpecialStyles,
) -> Result<String, PpenWriteError> {
    let mut ev = read_ppen(fixture("lincoln-park.ppen").as_bytes()).unwrap();
    ev.specials = specials;
    write_ppen_styled(&ev, &styles, &scratch_options()).map(|w| w.text)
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
    let (ev, styles) = read_styled(&base());
    // The variant is what it always was; the look comes beside it.
    assert_eq!(
        special(&ev, 23),
        &Special::Text {
            id: Some(23),
            pt: pt(100.0, 100.0),
            text: "Hello".into(),
            size_mm: 4.5,
            courses: all(),
        }
    );
    assert_eq!(
        styles.texts[&index_of(&ev, 23)],
        TextStyle {
            font: "Verdana".into(),
            bold: true,
            italic: false,
            auto_size: false,
            box_mm: Some((25.0, 8.0)),
            color: Some(SpecialColor::Black),
        }
    );
    // No font height: the box height is the size, and Purple Pen fits the text into the box.
    let Special::Text { size_mm, .. } = special(&ev, 24) else {
        panic!("text")
    };
    assert_eq!(*size_mm, 6.0);
    assert_eq!(
        styles.texts[&index_of(&ev, 24)],
        TextStyle {
            font: "Arial".into(),
            bold: false,
            italic: true,
            auto_size: true,
            box_mm: Some((20.0, 6.0)),
            color: None,
        }
    );
}

#[test]
fn reads_the_appearance_of_a_line() {
    let (ev, styles) = read_styled(&base());
    assert_eq!(
        styles.lines[&index_of(&ev, 25)],
        LineAppearance {
            kind: LineKind::Double,
            color: SpecialColor::Purple,
            width_mm: 0.6,
            gap_mm: Some(0.2),
            dash_mm: None,
        }
    );
    let xml = base().replace(
        "color=\"purple\" line-width=\"0.6\"",
        "color=\"0.1,0.2,0.3,0.4\" line-width=\"0.6\"",
    );
    let (ev, styles) = read_styled(&xml);
    assert_eq!(
        styles.lines[&index_of(&ev, 25)].color,
        SpecialColor::Cmyk {
            c: 0.1,
            m: 0.2,
            y: 0.3,
            k: 0.4
        }
    );
    // The plain reader gives the same event and no look.
    assert_eq!(read_ppen(xml.as_bytes()).unwrap(), ev);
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
    assert!(unknown.is_empty(), "{unknown:?}");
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
    let mut styles = SpecialStyles::default();
    styles.texts.insert(
        0,
        TextStyle {
            font: "Verdana".into(),
            bold: true,
            italic: false,
            auto_size: false,
            box_mm: Some((25.0, 8.0)),
            color: Some(SpecialColor::LowerPurple),
        },
    );
    let text = scratch_styled(
        vec![Special::Text {
            id: None,
            pt: pt(100.0, 100.0),
            text: "Hello & <you>".into(),
            size_mm: 4.5,
            courses: all(),
        }],
        styles.clone(),
    )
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
    let (ev, read) = read_styled(&text);
    assert!(matches!(
        &ev.specials[0],
        Special::Text { text, size_mm, .. } if text == "Hello & <you>" && *size_mm == 4.5
    ));
    assert_eq!(read, styles);
}

#[test]
fn scratch_works_out_the_box_of_a_text_that_has_none() {
    // No look at all (also what `write_ppen` does): Purple Pen's default, a box from the text and its size.
    let text = scratch_with(vec![Special::Text {
        id: None,
        pt: pt(10.0, 50.0),
        text: "Water\nahead".into(),
        size_mm: 3.0,
        courses: all(),
    }])
    .unwrap();
    let (ev, styles) = read_styled(&text);
    let Special::Text { pt: p, size_mm, .. } = &ev.specials[0] else {
        panic!("text")
    };
    assert_eq!((p.x_mm, p.y_mm, *size_mm), (10.0, 50.0, 3.0));
    let style = &styles.texts[&0];
    assert_eq!(style.font, "Arial");
    let (w, h) = style.box_mm.expect("a box was written");
    // Wide enough for the longer line and tall enough for two lines of 3 mm.
    assert!(w >= 5.0 * 3.0 * 0.5, "{w}");
    assert!(h >= 2.0 * 3.0, "{h}");
}

#[test]
fn scratch_writes_the_appearance_of_a_line() {
    let line = || Special::Line {
        id: None,
        path: vec![pt(2.0, 1.0), pt(8.0, 9.0)],
        courses: all(),
    };
    let mut styles = SpecialStyles::default();
    styles.lines.insert(
        0,
        LineAppearance {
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
        },
    );
    let text = scratch_styled(vec![line(), line()], styles).unwrap();
    let t = lf(&text);
    assert!(
        t.contains("<appearance line-kind=\"dashed\" color=\"0,1,1,0\" line-width=\"0.6\" gap-size=\"0.4\" dash-size=\"1.5\" />"),
        "{t}"
    );
    // A line without a look of its own keeps the one Purple Pen gives a new line.
    assert!(
        t.contains("<appearance line-kind=\"single\" color=\"purple\" line-width=\"0.35\" />"),
        "{t}"
    );
    let (_, read) = read_styled(&text);
    assert_eq!(read.lines[&0].dash_mm, Some(1.5));
    assert_eq!(read.lines[&1], LineAppearance::default());
}

#[test]
fn what_the_reader_gives_the_scratch_writer_writes_back() {
    let (ev, styles) = read_styled(&base());
    let text = write_ppen_styled(&ev, &styles, &scratch_options())
        .unwrap()
        .text;
    let (again, again_styles) = read_styled(&text);
    assert_eq!(ev.specials.len(), 10);
    assert_eq!(again.specials.len(), 10);
    for (a, b) in ev.specials.iter().zip(&again.specials) {
        assert_eq!(
            a.clone().map_points(|p| (p.x_mm as f32, p.y_mm as f32)),
            b.clone().map_points(|p| (p.x_mm as f32, p.y_mm as f32))
        );
    }
    // An ellipse without an `appearance` is written with Purple Pen's new-line look, as a line is.
    let mut expected = styles.clone();
    expected
        .lines
        .insert(index_of(&ev, 29), LineAppearance::default());
    assert_eq!(expected, again_styles);
}

// --- Patch ------------------------------------------------------------------------------------------------

fn own_ids() -> PatchOptions {
    PatchOptions {
        ids_from_base: true,
        ..PatchOptions::default()
    }
}

fn patch(base: &str, ev: &RawEvent, styles: &SpecialStyles) -> String {
    write_ppen_patch_styled(base.as_bytes(), ev, styles, &own_ids())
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

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

#[test]
fn a_patch_with_the_event_read_from_the_base_changes_no_byte() {
    let b = base();
    let (ev, styles) = read_styled(&b);
    assert_eq!(patch(&b, &ev, &styles), b);
    // Without any look, the file's own is kept.
    assert_eq!(patch(&b, &ev, &SpecialStyles::default()), b);
}

#[test]
fn moving_a_registration_mark_changes_its_location_only() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    for s in &mut ev.specials {
        if let Special::RegistrationMark { pt: p, .. } = s {
            *p = pt(12.0, 22.0);
        }
    }
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [pair(
            "<location x=\"10\" y=\"20\" />",
            "<location x=\"12\" y=\"22\" />"
        )]
    );
}

#[test]
fn turning_an_optional_crossing_changes_its_orientation_only() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    for s in &mut ev.specials {
        if let Special::OptionalCrossing {
            orientation_deg, ..
        } = s
        {
            *orientation_deg = 45.0;
        }
    }
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [pair(
            "<special-object id=\"21\" kind=\"optional-crossing-point\" orientation=\"30\" stretch=\"1.5\">",
            "<special-object id=\"21\" kind=\"optional-crossing-point\" orientation=\"45\" stretch=\"1.5\">"
        )]
    );
}

#[test]
fn editing_a_text_changes_its_text_and_leaves_box_and_font() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    for s in &mut ev.specials {
        if let Special::Text {
            id: Some(23), text, ..
        } = s
        {
            *text = "Hallo".into();
        }
    }
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [pair("<text>Hello</text>", "<text>Hallo</text>")]
    );
}

#[test]
fn restyling_a_text_changes_font_and_colour_lines_only() {
    let b = base();
    let (mut ev, mut styles) = read_styled(&b);
    let i = index_of(&ev, 23);
    let style = styles.texts.get_mut(&i).unwrap();
    style.font = "Arial".into();
    style.bold = false;
    style.color = Some(SpecialColor::Purple);
    if let Special::Text { size_mm, .. } = &mut ev.specials[i] {
        *size_mm = 5.0;
    }
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [
            pair(
                "<font name=\"Verdana\" bold=\"true\" italic=\"false\" height=\"4.5\" />",
                "<font name=\"Arial\" bold=\"false\" italic=\"false\" height=\"5\" />"
            ),
            pair(
                "<appearance color=\"black\" />",
                "<appearance color=\"purple\" />"
            )
        ]
    );
}

#[test]
fn a_text_without_a_box_keeps_the_box_of_the_file() {
    let b = base();
    let (ev, mut styles) = read_styled(&b);
    for t in styles.texts.values_mut() {
        t.box_mm = None;
    }
    assert_eq!(patch(&b, &ev, &styles), b);
}

#[test]
fn a_text_without_a_box_gets_a_new_one_when_its_text_changes() {
    let b = base();
    let (mut ev, mut styles) = read_styled(&b);
    let i = index_of(&ev, 23);
    styles.texts.get_mut(&i).unwrap().box_mm = None;
    if let Special::Text { text, .. } = &mut ev.specials[i] {
        *text = "Hello, wider".into();
    }
    let out = patch(&b, &ev, &styles);
    let (again, read) = read_styled(&out);
    let (w, _) = read.texts[&index_of(&again, 23)].box_mm.unwrap();
    assert!(w > 25.0, "{w}");
}

#[test]
fn widening_a_line_changes_its_appearance_line_only() {
    let b = base();
    let (ev, mut styles) = read_styled(&b);
    styles.lines.get_mut(&index_of(&ev, 25)).unwrap().width_mm = 1.0;
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [pair(
            "<appearance line-kind=\"double\" color=\"purple\" line-width=\"0.6\" gap-size=\"0.2\" />",
            "<appearance line-kind=\"double\" color=\"purple\" line-width=\"1\" gap-size=\"0.2\" />"
        )]
    );
}

#[test]
fn changing_image_data_and_columns_changes_those_lines_only() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    for s in &mut ev.specials {
        match s {
            Special::Image { data_base64, .. } => *data_base64 = "AAEC".into(),
            Special::Descriptions { columns, .. } => *columns = Some(3),
            _ => {}
        }
    }
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [
            pair(
                "<image-data format=\"png\">AAECAw==</image-data>",
                "<image-data format=\"png\">AAEC</image-data>"
            ),
            pair(
                "<appearance columns=\"2\" />",
                "<appearance columns=\"3\" />"
            )
        ]
    );
}

#[test]
fn a_new_text_is_added_to_a_patched_file() {
    let b = base();
    let (mut ev, mut styles) = read_styled(&b);
    ev.specials.push(Special::Text {
        id: None,
        pt: pt(5.0, 5.0),
        text: "New".into(),
        size_mm: 3.0,
        courses: all(),
    });
    // With a look of its own, and then a second one without.
    styles.texts.insert(
        ev.specials.len() - 1,
        TextStyle {
            font: "Courier New".into(),
            ..TextStyle::default()
        },
    );
    ev.specials.push(Special::Text {
        id: None,
        pt: pt(5.0, 15.0),
        text: "Plain".into(),
        size_mm: 3.0,
        courses: all(),
    });
    let out = patch(&b, &ev, &styles);
    let (again, read) = read_styled(&out);
    assert_eq!(again.specials.len(), ev.specials.len());
    let new = again
        .specials
        .iter()
        .position(|s| matches!(s, Special::Text { text, .. } if text == "New"))
        .unwrap();
    assert_eq!(read.texts[&new].font, "Courier New");
    let plain = again
        .specials
        .iter()
        .position(|s| matches!(s, Special::Text { text, .. } if text == "Plain"))
        .unwrap();
    assert_eq!(read.texts[&plain].font, "Arial");
    // Everything before the new objects is as it was.
    assert!(out.starts_with(&b[..b.find("</course-scribe-event>").unwrap()]));
}

#[test]
fn an_object_left_out_of_the_event_stays_in_the_patched_file() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    ev.specials
        .retain(|s| !matches!(s, Special::RegistrationMark { .. }));
    // The styles are by index: dropping the first special shifts them, so the look goes with the new order.
    let mut shifted = SpecialStyles::default();
    for (i, t) in &styles.texts {
        shifted.texts.insert(i - 1, t.clone());
    }
    for (i, l) in &styles.lines {
        shifted.lines.insert(i - 1, *l);
    }
    // Left out of the event, an object of the file is kept; only a deletion removes it.
    let kept = patch(&b, &ev, &shifted);
    assert!(kept.contains("kind=\"rectangle\"") && kept.contains("registration-mark"));
    assert!(kept.contains("kind=\"ellipse\""));
    let gone = write_ppen_patch_styled(
        b.as_bytes(),
        &ev,
        &shifted,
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

// --- Rectangle and ellipse (ADR 0059) ---------------------------------------------------------------------

#[test]
fn reads_a_rectangle_with_look_and_corner_radius() {
    let (ev, styles) = read_styled(&base());
    let i = index_of(&ev, 28);
    assert_eq!(
        ev.specials[i],
        Special::Rectangle {
            id: Some(28),
            from: pt(1.0, 2.0),
            to: pt(3.0, 4.0),
            corner_radius_mm: 2.0,
            courses: all()
        }
    );
    assert_eq!(
        styles.lines[&i],
        LineAppearance {
            kind: LineKind::Dashed,
            color: SpecialColor::Cmyk {
                c: 0.0,
                m: 1.0,
                y: 1.0,
                k: 0.0
            },
            width_mm: 0.6,
            gap_mm: Some(0.4),
            dash_mm: Some(1.5),
        }
    );
    assert!(!ev.notes.iter().any(
        |n| matches!(n, CourseNote::UnknownElement(s) if s.contains("rectangle") || s.contains("ellipse"))
    ));
}

#[test]
fn reads_an_ellipse() {
    let (ev, styles) = read_styled(&base());
    let i = index_of(&ev, 29);
    assert_eq!(
        ev.specials[i],
        Special::Ellipse {
            id: Some(29),
            from: pt(5.0, 6.0),
            to: pt(9.0, 8.0),
            courses: all()
        }
    );
    // No `appearance` in the file: no look of its own, as for a line.
    assert!(!styles.lines.contains_key(&i));
    assert_eq!(ev.specials[i].points(), 2);
}

#[test]
fn a_rectangle_without_two_locations_is_noted() {
    let xml = base().replace("    <location x=\"3\" y=\"4\" />\r\n", "");
    let ev = read_ppen(xml.as_bytes()).unwrap();
    assert!(ev.specials.iter().all(|s| s.id() != Some(28)));
    assert!(ev.notes.contains(&CourseNote::UnknownElement(
        "special:rectangle without a box".into()
    )));
}

#[test]
fn scratch_writes_rectangle_and_ellipse() {
    let text = scratch_styled(
        vec![
            Special::Rectangle {
                id: None,
                from: pt(1.0, 2.0),
                to: pt(3.0, 4.0),
                corner_radius_mm: 2.0,
                courses: all(),
            },
            Special::Ellipse {
                id: None,
                from: pt(5.0, 6.0),
                to: pt(9.0, 8.0),
                courses: all(),
            },
        ],
        SpecialStyles {
            lines: [(
                0,
                LineAppearance {
                    kind: LineKind::Dashed,
                    color: SpecialColor::Black,
                    width_mm: 0.6,
                    gap_mm: Some(0.4),
                    dash_mm: Some(1.5),
                },
            )]
            .into(),
            ..SpecialStyles::default()
        },
    )
    .unwrap();
    let t = lf(&text);
    assert!(
        t.contains(
            "<appearance line-kind=\"dashed\" color=\"black\" line-width=\"0.6\" gap-size=\"0.4\" dash-size=\"1.5\" corner-radius=\"2\" />"
        ),
        "{t}"
    );
    // The ellipse has no look of its own: Purple Pen's new line, and no corner radius.
    assert!(
        t.contains("<appearance line-kind=\"single\" color=\"purple\" line-width=\"0.35\" />"),
        "{t}"
    );
    assert!(t.contains("kind=\"rectangle\"") && t.contains("kind=\"ellipse\""));
    let (ev, styles) = read_styled(&text);
    assert_eq!(ev.specials.len(), 2);
    assert_eq!(
        ev.specials[0],
        Special::Rectangle {
            id: Some(1),
            from: pt(1.0, 2.0),
            to: pt(3.0, 4.0),
            corner_radius_mm: 2.0,
            courses: all()
        }
    );
    assert_eq!(styles.lines[&1], LineAppearance::default());
}

#[test]
fn a_negative_corner_radius_is_refused() {
    let r = scratch_with(vec![Special::Rectangle {
        id: None,
        from: pt(1.0, 2.0),
        to: pt(3.0, 4.0),
        corner_radius_mm: -1.0,
        courses: all(),
    }]);
    assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{r:?}");
}

#[test]
fn patch_changes_only_the_moved_rectangle() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    for s in &mut ev.specials {
        if let Special::Rectangle { to, .. } = s {
            *to = pt(30.0, 40.0);
        }
    }
    let out = patch(&b, &ev, &styles);
    assert_eq!(
        changed_lines(&b, &out),
        [pair(
            "<location x=\"3\" y=\"4\" />",
            "<location x=\"30\" y=\"40\" />"
        )]
    );
}

#[test]
fn patch_changes_the_corner_radius_in_the_appearance_only() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    for s in &mut ev.specials {
        if let Special::Rectangle {
            corner_radius_mm, ..
        } = s
        {
            *corner_radius_mm = 3.5;
        }
    }
    let out = patch(&b, &ev, &styles);
    let changed = changed_lines(&b, &out);
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(
        changed[0].1.contains("corner-radius=\"3.5\""),
        "{changed:?}"
    );
}

#[test]
fn patch_adds_and_deletes_an_ellipse() {
    let b = base();
    let (mut ev, styles) = read_styled(&b);
    ev.specials.push(Special::Ellipse {
        id: None,
        from: pt(10.0, 10.0),
        to: pt(20.0, 15.0),
        courses: all(),
    });
    let added = patch(&b, &ev, &styles);
    assert!(added.starts_with(&b[..b.find("</course-scribe-event>").unwrap()]));
    let (again, _) = read_styled(&added);
    assert_eq!(again.specials.len(), ev.specials.len());
    // Deleting the ellipse of the file removes its element and nothing else.
    let (mut ev, styles) = read_styled(&b);
    let i = index_of(&ev, 29);
    ev.specials.remove(i);
    let gone = write_ppen_patch_styled(
        b.as_bytes(),
        &ev,
        &styles,
        &PatchOptions {
            ids_from_base: true,
            delete: Deletions {
                specials: vec![29],
                ..Deletions::default()
            },
        },
    )
    .unwrap()
    .text;
    assert!(!gone.contains("kind=\"ellipse\"") && gone.contains("kind=\"rectangle\""));
}

#[test]
fn rectangle_and_ellipse_map_points_and_report_courses() {
    let r = Special::Rectangle {
        id: Some(1),
        from: pt(1.0, 2.0),
        to: pt(3.0, 4.0),
        corner_radius_mm: 1.0,
        courses: CourseFilter::Only(vec!["A".into()]),
    };
    assert_eq!(r.points(), 2);
    assert_eq!(r.id(), Some(1));
    assert_eq!(r.courses(), &CourseFilter::Only(vec!["A".into()]));
    let moved = r.map_points(|p| (p.x_mm * 2.0, p.y_mm));
    assert_eq!(
        moved,
        Special::Rectangle {
            id: Some(1),
            from: (2.0, 2.0),
            to: (6.0, 4.0),
            corner_radius_mm: 1.0,
            courses: CourseFilter::Only(vec!["A".into()]),
        }
    );
}
