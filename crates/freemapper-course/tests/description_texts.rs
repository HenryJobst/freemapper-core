// SPDX-License-Identifier: AGPL-3.0-or-later

//! `read_ppen_descriptions` and `VariationCourse::visits` (core ADR 0065): the texts of the control description,
//! by control code and by the visit of a control.

use freemapper_course::{
    CourseError, DescriptionKind, DescriptionTexts, read_ppen_descriptions, read_ppen_styled,
    read_ppen_with_variations,
};

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/courses/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("\r\n", "\n")
}

fn texts(src: &str) -> DescriptionTexts {
    read_ppen_descriptions(src.as_bytes()).unwrap()
}

fn edited(from: &str, to: &str) -> String {
    let src = fixture("ppen/extras.ppen");
    assert!(src.contains(from), "{from}");
    src.replacen(from, to, 1)
}

#[test]
fn the_texts_of_controls_visits_and_symbols_are_read() {
    let t = texts(&fixture("ppen/extras.ppen"));
    let start = &t.controls["STA1"];
    assert_eq!(start.before.as_deref(), Some("Start in the yard"));
    assert_eq!(start.after.as_deref(), Some("Follow the tape"));
    let c31 = &t.controls["31"];
    assert_eq!(c31.description.as_deref(), Some("Look for the flamingo"));
    assert_eq!(c31.before.as_deref(), Some("Above"));
    assert!(!t.controls.contains_key("32"));
    let visit = &t.visits[&3];
    assert_eq!(visit.text_before.as_deref(), Some("Take care"));
    assert_eq!(visit.text_after.as_deref(), Some("Two lines|apart"));
    assert_eq!(t.visits.len(), 1);
    assert_eq!(t.stops[&1], [1, 2, 3, 4, 5]);
    assert_eq!(t.symbols.len(), 2);
    assert!(t.symbols[0].show_key && !t.symbols[1].show_key);
}

#[test]
fn the_kind_of_the_description_is_read_per_course() {
    for (value, kind) in [
        ("symbols", DescriptionKind::Symbols),
        ("text", DescriptionKind::Text),
        ("symbols-and-text", DescriptionKind::SymbolsAndText),
        ("pictures", DescriptionKind::Symbols),
    ] {
        let from = "<options print-scale=\"5000\" description-kind=\"symbols\" />";
        let src = edited(from, &from.replace("symbols", value));
        assert_eq!(texts(&src).kinds[&1], kind, "{value}");
    }
    // Purple Pen refuses a course without the attribute; here it is a course with symbols.
    let src = edited(
        " description-kind=\"symbols\" />\n  </course>",
        " />\n  </course>",
    );
    assert_eq!(texts(&src).kinds[&1], DescriptionKind::Symbols);
}

#[test]
fn a_control_visited_twice_keeps_its_lines_apart() {
    let src = edited(
        "<course-control id=\"4\" control=\"4\">\n    <next course-control=\"5\" />",
        "<course-control id=\"4\" control=\"3\">\n    <next course-control=\"5\" />\n    \
         <description-text-line location=\"before\">Again</description-text-line>",
    );
    let t = texts(&src);
    assert_eq!(t.visits[&3].text_before.as_deref(), Some("Take care"));
    assert_eq!(t.visits[&4].text_before.as_deref(), Some("Again"));
}

#[test]
fn a_file_without_texts_has_none() {
    let t = texts(&fixture("ppen/lincoln-park.ppen"));
    assert!(t.controls.is_empty() && t.visits.is_empty() && t.symbols.is_empty());
    assert!(!t.stops.is_empty());
}

#[test]
fn a_text_over_the_limit_is_named_and_a_broken_punch_pattern_does_not_matter() {
    let long = "x".repeat(10_001);
    let src = edited("Look for the flamingo", &long);
    assert!(read_ppen_styled(src.as_bytes()).is_ok());
    let err = read_ppen_descriptions(src.as_bytes()).unwrap_err();
    assert!(
        matches!(&err, CourseError::Limit(s) if s.contains("description text")),
        "{err}"
    );
    let src = edited("<punch-pattern size=\"5\">", "<punch-pattern size=\"99\">");
    assert_eq!(
        texts(&src).controls["31"].description.as_deref(),
        Some("Look for the flamingo")
    );
}

/// `visits` names the course-controls `expand` walks through, one per stop.
#[test]
fn the_visits_of_a_variation_follow_its_stops() {
    let src = fixture("ppen/gaffle.ppen");
    let t = texts(&src);
    let (_, v) = read_ppen_with_variations(src.as_bytes()).unwrap();
    let mut routes = 0;
    for course in &v.courses {
        assert!(!t.stops.contains_key(&course.id.unwrap()));
        assert!(t.kinds.contains_key(&course.id.unwrap()));
        let mut seen = std::collections::HashSet::new();
        for code in course.first_codes(100) {
            let stops = course.expand(&code).unwrap().stops;
            let visits = course.visits(&code).unwrap();
            assert_eq!(visits.len(), stops.len(), "{code}");
            assert!(seen.insert(visits), "{code}: a route of its own");
            routes += 1;
        }
        assert!(course.visits("nonsense").is_err());
    }
    assert!(routes > 1);
}
