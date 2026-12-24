// SPDX-License-Identifier: AGPL-3.0-or-later

//! `read_ppen_full`: what the model leaves out of a `.ppen` (core ADR 0060): punch patterns and card, own texts
//! and text lines, custom symbol texts, the description standard and language, the look of the course and a map
//! issue point's place.

use freemapper_course::extras::{
    Appearance, MAX_EXTRA_TEXT_CHARS, MapIssueAt, PpenExtras, PurpleBlend,
};
use freemapper_course::{
    CourseError, ItemScaling, RawEvent, read_ppen, read_ppen_full, read_ppen_styled,
    read_ppen_with_appearance,
};

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/courses/ppen/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

fn full(name: &str) -> (RawEvent, PpenExtras) {
    let (ev, _, extras) = read_ppen_full(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    (ev, extras)
}

fn control(ev: &RawEvent, code: &str) -> usize {
    ev.controls
        .iter()
        .position(|c| c.code == code)
        .unwrap_or_else(|| panic!("no control {code}"))
}

/// `extras.ppen` with `from` replaced by `to`, as text.
fn edited(from: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(fixture("extras.ppen")).unwrap();
    assert!(text.contains(from), "{from}");
    text.replacen(from, to, 1).into_bytes()
}

#[test]
fn the_full_reader_gives_the_event_and_the_styles_the_others_give() {
    for name in ["sampleevent8.ppen", "extras.ppen", "lincoln-park.ppen"] {
        let bytes = fixture(name);
        let (event, styles, _) = read_ppen_full(&bytes).unwrap();
        assert_eq!(read_ppen(&bytes).unwrap(), event, "{name}");
        assert_eq!(read_ppen_styled(&bytes).unwrap(), (event, styles), "{name}");
    }
}

#[test]
fn a_file_without_extras_has_almost_none() {
    let (_, extras) = full("lincoln-park.ppen");
    assert!(extras.controls.is_empty() && extras.stops.is_empty());
    assert_eq!(extras.event.symbol_texts, None);
    assert_eq!(extras.event.description_lang.as_deref(), Some("en"));
}

#[test]
fn reads_the_punch_pattern_of_control_38() {
    let (ev, extras) = full("sampleevent8.ppen");
    let i = control(&ev, "38");
    let p = extras.controls[&i].punch.as_ref().unwrap();
    assert_eq!(p.size, 7);
    assert_eq!(p.dots.len(), 49);
    let row: String = p.dots[..7]
        .iter()
        .map(|d| if *d { '1' } else { '0' })
        .collect();
    assert_eq!(row, "0100010");
    let last: String = p.dots[42..]
        .iter()
        .map(|d| if *d { '1' } else { '0' })
        .collect();
    assert_eq!(last, "0001000");
}

#[test]
fn reads_punch_card() {
    let (_, extras) = full("sampleevent8.ppen");
    let card = extras.event.punch_card.unwrap();
    assert_eq!(card.rows, Some(3));
    assert_eq!(card.columns, Some(8));
    assert_eq!(card.left_to_right, Some(true));
    assert_eq!(card.top_to_bottom, Some(false));
}

#[test]
fn reads_custom_symbol_text() {
    let (_, extras) = full("sampleevent8.ppen");
    let symbols = extras.event.symbol_texts.unwrap();
    assert_eq!(symbols.len(), 1);
    let s = &symbols[0];
    assert_eq!(s.iof_ref, "6.2");
    assert!(!s.show_key);
    assert_eq!(s.texts.len(), 2);
    assert_eq!(
        (s.texts[0].lang.as_str(), s.texts[0].text.as_str()),
        ("en", "garden flamingo")
    );
    assert!(!s.texts[0].plural);
    assert_eq!(s.texts[1].text, "special items");
    assert!(s.texts[1].plural);
}

#[test]
fn reads_standard_language_and_appearance() {
    let (_, extras) = full("sampleevent8.ppen");
    assert_eq!(extras.event.description_standard.as_deref(), Some("2018"));
    assert_eq!(extras.event.description_lang.as_deref(), Some("en"));
    let a = extras.event.appearance.unwrap();
    assert_eq!(a.scale_sizes, Some(ItemScaling::None));
    assert_eq!(a.auto_leg_gap_mm, Some(3.5));
    assert_eq!(a.blend, Some(PurpleBlend::Off));
    assert_eq!(a.descriptions_purple, Some(false));
    assert_eq!(a.ocad_overprint, Some(false));
    // What the file leaves out stays out.
    assert_eq!(a.circle_size_ratio, None);
    assert_eq!(a.number_font, None);
    assert_eq!(a.purple_cmyk, None);
}

#[test]
fn reads_every_attribute_of_the_appearance() {
    let (_, extras) = full("extras.ppen");
    assert_eq!(
        extras.event.appearance.unwrap(),
        Appearance {
            circle_size_ratio: Some(1.2),
            line_width_ratio: Some(0.8),
            center_dot_mm: Some(0.5),
            number_size_ratio: Some(1.1),
            number_bold: Some(true),
            number_font: Some("Roboto".into()),
            number_outline_mm: Some(0.3),
            auto_leg_gap_mm: Some(3.5),
            scale_sizes: Some(ItemScaling::RelativeToMap),
            blend: Some(PurpleBlend::Layer { map_layer: 4 }),
            purple_cmyk: Some([0.1, 1.0, 0.9, 0.0]),
            descriptions_purple: Some(true),
            ocad_overprint: Some(true),
        }
    );
    assert_eq!(extras.event.description_lang.as_deref(), Some("de"));
}

#[test]
fn the_purple_is_read_only_when_all_four_values_are_there() {
    let bytes = edited(r#" purple-black="0""#, "");
    let (_, _, extras) = read_ppen_full(&bytes).unwrap();
    assert_eq!(extras.event.appearance.unwrap().purple_cmyk, None);
}

#[test]
fn reads_text_lines_of_control_and_stop() {
    let (ev, extras) = full("extras.ppen");
    let start = ev.controls.iter().position(|c| c.code == "STA1").unwrap();
    let e = &extras.controls[&start];
    assert_eq!(e.text_before.as_deref(), Some("Start in the yard"));
    assert_eq!(e.text_after.as_deref(), Some("Follow the tape"));
    let finish = ev.controls.iter().position(|c| c.code == "FIN1").unwrap();
    assert_eq!(
        extras.controls[&finish].text_after.as_deref(),
        Some("Run to the hall")
    );
    assert_eq!(extras.controls[&finish].text_before, None);
    // The visit of control 31 is the third stop of the only course: map issue, start, 31.
    assert_eq!(ev.courses[0].stops[2].control, "31");
    let stop = &extras.stops[&(0, 2)];
    assert_eq!(stop.text_before.as_deref(), Some("Take care"));
    assert_eq!(stop.text_after.as_deref(), Some("Two lines|apart"));
    assert_eq!(extras.stops.len(), 1);
}

#[test]
fn reads_description_text_and_punch_pattern_of_a_control() {
    let (ev, extras) = full("extras.ppen");
    let e = &extras.controls[&control(&ev, "31")];
    assert_eq!(e.description_text.as_deref(), Some("Look for the flamingo"));
    assert_eq!(e.text_before.as_deref(), Some("Above"));
    let p = e.punch.as_ref().unwrap();
    assert_eq!(p.size, 5);
    assert!(p.dots[0] && !p.dots[1] && p.dots[4]);
    assert!(!extras.controls.contains_key(&control(&ev, "32")));
}

#[test]
fn reads_map_issue_and_its_location() {
    let (ev, extras) = full("extras.ppen");
    let issue = ev.controls.iter().position(|c| c.code == "ISSUE1").unwrap();
    assert_eq!(
        extras.controls[&issue].map_issue,
        Some(MapIssueAt::Beginning)
    );
    let middle = edited(
        r#"map-issue-location="beginning""#,
        r#"map-issue-location="middle""#,
    );
    let (_, _, extras) = read_ppen_full(&middle).unwrap();
    assert_eq!(extras.controls[&issue].map_issue, Some(MapIssueAt::Middle));
    // Only a map issue point has one.
    assert!(
        extras
            .controls
            .values()
            .filter(|c| c.map_issue.is_some())
            .count()
            == 1
    );
}

#[test]
fn reads_text_with_markup_characters() {
    let (_, extras) = full("extras.ppen");
    let symbols = extras.event.symbol_texts.unwrap();
    assert_eq!(symbols.len(), 2);
    assert_eq!(symbols[0].texts[2].gender, "n");
    assert_eq!(symbols[0].texts[2].case, "dative");
    assert_eq!(symbols[0].texts[2].modified_case, "genitive");
    assert_eq!(symbols[0].texts[2].lang, "de");
    assert!(symbols[0].show_key);
    assert_eq!(symbols[1].texts[0].text, "fence & <post>");
    assert!(!symbols[1].show_key);
}

// --- Guards -------------------------------------------------------------------------------------------

fn refused(bytes: &[u8]) -> String {
    match read_ppen_full(bytes) {
        Err(e @ (CourseError::Xml(_) | CourseError::Limit(_))) => e.to_string(),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_short_punch_pattern_is_an_error() {
    let msg = refused(&edited(
        "10001\n01010\n00100\n01010\n10001\n"
            .replace('\n', "\r\n")
            .as_str(),
        "10001\r\n01010\r\n",
    ));
    assert!(msg.contains("punch"), "{msg}");
}

#[test]
fn punch_pattern_size_over_32_is_refused() {
    for size in ["33", "1000", "0", "-1"] {
        let msg = refused(&edited(
            r#"punch-pattern size="5""#,
            &format!(r#"punch-pattern size="{size}""#),
        ));
        assert!(msg.contains("punch"), "{size}: {msg}");
    }
    // 32 is the largest edge, with its 1024 dots.
    let rows = "1".repeat(32 * 32);
    let ok = edited("10001\r\n01010\r\n00100\r\n01010\r\n10001", &rows)
        .into_iter()
        .collect::<Vec<u8>>();
    let ok = String::from_utf8(ok).unwrap().replacen(
        r#"punch-pattern size="5""#,
        r#"punch-pattern size="32""#,
        1,
    );
    let (ev, _, extras) = read_ppen_full(ok.as_bytes()).unwrap();
    let p = extras.controls[&control(&ev, "31")].punch.as_ref().unwrap();
    assert_eq!((p.size, p.dots.len()), (32, 1024));
}

#[test]
fn old_style_symbol_text_reads_as_english() {
    let bytes = edited("<text lang=\"en\">fence &amp; &lt;post&gt;</text>", "fence");
    let (_, _, extras) = read_ppen_full(&bytes).unwrap();
    let s = &extras.event.symbol_texts.unwrap()[1];
    assert_eq!(s.texts.len(), 1);
    assert_eq!(
        (s.texts[0].lang.as_str(), s.texts[0].text.as_str()),
        ("en", "fence")
    );
    assert!(!s.texts[0].plural);
}

#[test]
fn a_text_over_the_limit_is_refused() {
    let long = "x".repeat(MAX_EXTRA_TEXT_CHARS + 1);
    let msg = refused(&edited("Look for the flamingo", &long));
    assert!(msg.contains("description text"), "{msg}");
    // At the limit it reads, with its line breaks.
    let text = format!(
        "{}\n{}",
        "y".repeat(MAX_EXTRA_TEXT_CHARS / 2),
        "z".repeat(MAX_EXTRA_TEXT_CHARS / 2 - 1)
    );
    let (ev, _, extras) = read_ppen_full(&edited("Look for the flamingo", &text)).unwrap();
    assert_eq!(
        extras.controls[&control(&ev, "31")]
            .description_text
            .as_deref(),
        Some(text.as_str())
    );
}

#[test]
fn extras_text_counts_against_the_text_budget() {
    // 1 800 controls with a text of 10 000 characters each are 18 MB of text, past the 16 MiB budget.
    let text = "t".repeat(MAX_EXTRA_TEXT_CHARS);
    let mut xml = String::from(
        "<course-scribe-event>\n<event id=\"1\"><map kind=\"none\" scale=\"5000\" /></event>\n",
    );
    for i in 1..=1_800 {
        xml.push_str(&format!(
            "<control id=\"{i}\" kind=\"normal\"><code>{i}</code><location x=\"1\" y=\"1\" />\
             <description-text>{text}</description-text></control>\n"
        ));
    }
    xml.push_str("</course-scribe-event>");
    // The plain readers do not copy the texts, so they read the file.
    assert!(read_ppen(xml.as_bytes()).is_ok());
    let msg = refused(xml.as_bytes());
    assert!(msg.contains("MiB"), "{msg}");
}

// --- The appearance alone -----------------------------------------------------------------------------

/// `extras.ppen` with the attribute `name` of `course-appearance` set to `value`.
fn with_setting(name: &str, value: &str) -> Vec<u8> {
    let text = String::from_utf8(fixture("extras.ppen")).unwrap();
    let start = text.find("<course-appearance").unwrap();
    let end = start + text[start..].find('>').unwrap();
    let element = &text[start..end];
    let key = format!(" {name}=\"");
    let element = match element.find(&key) {
        Some(at) => {
            let from = at + key.len();
            let to = from + element[from..].find('"').unwrap();
            format!("{}{value}{}", &element[..from], &element[to..])
        }
        None => element.replacen(
            "<course-appearance",
            &format!("<course-appearance{key}{value}\""),
            1,
        ),
    };
    format!("{}{element}{}", &text[..start], &text[end..]).into_bytes()
}

#[test]
fn the_appearance_reader_gives_the_settings_the_full_reader_gives() {
    for name in ["sampleevent8.ppen", "extras.ppen", "lincoln-park.ppen"] {
        let bytes = fixture(name);
        let (event, styles, appearance) = read_ppen_with_appearance(&bytes).unwrap();
        let (full_event, full_styles, extras) = read_ppen_full(&bytes).unwrap();
        assert_eq!((event, styles), (full_event, full_styles), "{name}");
        let full = extras
            .event
            .appearance
            .map(|a| freemapper_course::extras::Appearance {
                descriptions_purple: None,
                ocad_overprint: None,
                ..a
            });
        assert_eq!(
            appearance.unwrap().unwrap_or_default(),
            full.unwrap_or_default(),
            "{name}"
        );
    }
}

/// The full reader refuses this punch pattern; it says nothing about the look.
#[test]
fn the_appearance_reader_does_not_fail_on_other_extras() {
    let bytes = edited(r#"punch-pattern size="5""#, r#"punch-pattern size="0""#);
    assert!(read_ppen_full(&bytes).is_err());
    let (_, _, appearance) = read_ppen_with_appearance(&bytes).unwrap();
    assert!(appearance.unwrap().is_some());
}

#[test]
fn a_bad_setting_is_named_and_leaves_the_event_alone() {
    for (name, value) in [
        ("control-circle-size-ratio", "NaN"),
        ("number-outline-width", "INF"),
        ("number-bold", "yes"),
        ("line-width-ratio", "wide"),
    ] {
        let bytes = with_setting(name, value);
        let (event, _, appearance) = read_ppen_with_appearance(&bytes).unwrap();
        assert_eq!(event, read_ppen(&bytes).unwrap());
        let message = appearance.unwrap_err().to_string();
        assert!(message.contains(name), "{message}");
    }
}
