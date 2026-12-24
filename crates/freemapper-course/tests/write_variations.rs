// SPDX-License-Identifier: AGPL-3.0-or-later

//! Writing courses with forks and loops into a new `.ppen` and patching them into an existing one (ADR 0066).

use freemapper_course::extras::PpenExtras;
use freemapper_course::variation::{LegSpec, Node, Split, SplitKind, VariationCourse};
use freemapper_course::{
    DescriptionStandard, LineEnding, MapStandard, PpenMap, PpenWriteError, RawEvent,
    ScratchOptions, SpecialStyles, read_ppen_with_variations, write_ppen_variations,
};

const FILES: [&str; 6] = [
    "fork.ppen",
    "loop.ppen",
    "pp-examples.ppen",
    "ppen/variations.ppen",
    "ppen/relay.ppen",
    "ppen/gaffle.ppen",
];

fn file(path: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/courses/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn options() -> ScratchOptions {
    ScratchOptions {
        map: PpenMap::None,
        map_standard: MapStandard::Isom2000,
        description_standard: DescriptionStandard::Iof2004,
        description_lang: "en".into(),
        line_ending: LineEnding::Lf,
    }
}

fn write(ev: &RawEvent, v: &[VariationCourse]) -> Result<String, PpenWriteError> {
    write_ppen_variations(
        ev,
        v,
        &SpecialStyles::default(),
        &PpenExtras::default(),
        &options(),
    )
    .map(|w| w.text)
}

/// The course with its course-control ids replaced by the position of the node, so that two courses that
/// differ only in those ids compare equal.
fn numbered(c: &VariationCourse) -> VariationCourse {
    let mut nodes = c.nodes().to_vec();
    for (i, n) in nodes.iter_mut().enumerate() {
        n.cc = i as i64 + 1;
    }
    c.with_graph(nodes, c.splits().to_vec()).unwrap()
}

fn read_back(text: &str) -> (RawEvent, Vec<VariationCourse>) {
    let (ev, v) = read_ppen_with_variations(text.as_bytes()).unwrap();
    assert!(v.refused.is_empty(), "{:?}", v.refused);
    (ev, v.courses)
}

#[test]
fn every_fixture_reads_writes_and_reads_back_equal() {
    for f in FILES {
        let (ev, v) = read_ppen_with_variations(&file(f)).unwrap();
        assert!(v.refused.is_empty(), "{f}: {:?}", v.refused);
        assert!(!v.courses.is_empty(), "{f}");
        let text = write(&ev, &v.courses).unwrap_or_else(|e| panic!("{f}: {e}"));
        let (ev2, back) = read_back(&text);
        assert_eq!(back.len(), v.courses.len(), "{f}");
        for (a, b) in v.courses.iter().zip(&back) {
            assert_eq!(numbered(a), numbered(b), "{f}: {}", a.name);
            assert_eq!(a.codes().ok(), b.codes().ok(), "{f}: {}", a.name);
        }
        assert_eq!(ev2.courses.len(), ev.courses.len(), "{f}");
        // Written again, the file is the same bytes: ids are assigned in a fixed order.
        let again = write(&ev2, &back).unwrap();
        assert_eq!(again, text, "{f}");
    }
}

#[test]
fn a_fork_added_to_a_course_reads_back_and_has_the_shape_of_the_samples() {
    let (ev, v) = read_ppen_with_variations(&file("fork.ppen")).unwrap();
    let c = &v.courses[0];
    // Add a second fork after the first: the join (cc 7, control 5) becomes the first member of a new
    // fork with a second member at the same control and a different branch to the last stop.
    let mut nodes = c.nodes().to_vec();
    let join = nodes.iter().position(|n| n.cc == 7).unwrap();
    let last = nodes.iter().position(|n| n.cc == 8).unwrap();
    let mut other = Node::new(
        30,
        nodes[join].control_id,
        nodes[join].stop.clone(),
        Some(last),
    );
    other.next = Some(last);
    nodes.push(other);
    let at = nodes.len() - 1;
    let mut splits = c.splits().to_vec();
    splits.push(Split::new(SplitKind::Fork, last, vec![join, at]));
    let edited = c.with_graph(nodes, splits).unwrap();
    assert_eq!(edited.count(), c.count() * 2);
    let text = write(&ev, std::slice::from_ref(&edited)).unwrap();
    let (_, back) = read_back(&text);
    // The reader numbers the nodes in its own order, so the courses are compared by what they run.
    assert_eq!(back[0].count(), edited.count());
    assert_eq!(back[0].codes().unwrap(), edited.codes().unwrap());
    for code in edited.codes().unwrap() {
        let (a, b) = (
            edited.expand(&code).unwrap(),
            back[0].expand(&code).unwrap(),
        );
        assert_eq!(
            (a.name, a.stops, a.legs),
            (b.name, b.stops, b.legs),
            "{code}"
        );
    }
    assert_eq!(back[0].splits().len(), 2);
    // Purple Pen's shape: every member lists all members, with the same `variation-end`.
    assert_eq!(text.matches("variation=\"fork\"").count(), 4);
    assert_eq!(text.matches("<variation course-control=").count(), 8);
}

#[test]
fn a_course_made_with_from_graph_is_written_with_its_data() {
    let (ev, v) = read_ppen_with_variations(&file("loop.ppen")).unwrap();
    let c = &v.courses[0];
    let made = VariationCourse::from_graph("Schleife neu", c.nodes().to_vec(), c.splits().to_vec())
        .unwrap()
        .with_climb_m(Some(12.0))
        .with_secondary_title(Some("Zweiter Titel".into()))
        .with_load(Some(40))
        .with_hide_from_reports(true)
        .with_first_control_number(5)
        .with_length_m(Some(3000.0));
    let text = write(&ev, std::slice::from_ref(&made)).unwrap();
    let (_, back) = read_back(&text);
    let b = &back[0];
    assert_eq!(b.name, "Schleife neu");
    assert_eq!(b.climb_m(), Some(12.0));
    assert_eq!(b.secondary_title(), Some("Zweiter Titel"));
    assert_eq!(b.load(), Some(40));
    assert!(b.hide_from_reports());
    assert_eq!(b.first_control_number(), 5);
    assert_eq!(b.length_m(), Some(3000.0));
}

#[test]
fn legs_of_a_variation_course_are_written_and_shared_rules_apply() {
    let (ev, v) = read_ppen_with_variations(&file("fork.ppen")).unwrap();
    let c = &v.courses[0];
    // Control ids 3 ("32") to 5 ("34") is a pair only the fork course runs.
    let bend = freemapper_course::RawPoint {
        x_mm: 3.0,
        y_mm: 4.0,
    };
    let with = c
        .clone()
        .with_leg(3, 5, LegSpec::new(vec![bend], vec![(1.0, 2.0)]))
        .unwrap();
    let text = write(&ev, std::slice::from_ref(&with)).unwrap();
    let (_, back) = read_back(&text);
    let leg = back[0].leg(3, 5).expect("the leg is written");
    assert_eq!(leg.bends, vec![bend]);
    assert_eq!(leg.gaps, vec![(1.0, 2.0)]);
    // Control ids 1 to 2 are a pair the plain course "Plain" runs too, without bends.
    let clash = c
        .clone()
        .with_leg(1, 2, LegSpec::new(vec![bend], Vec::new()))
        .unwrap();
    let r = write(&ev, std::slice::from_ref(&clash));
    assert!(matches!(r, Err(PpenWriteError::SharedLeg { .. })), "{r:?}");
}

#[test]
fn a_variation_course_sits_among_the_plain_ones_at_its_index() {
    let (ev, v) = read_ppen_with_variations(&file("ppen/variations.ppen")).unwrap();
    let text = write(&ev, &v.courses).unwrap();
    let (ev2, back) = read_back(&text);
    for (a, b) in v.courses.iter().zip(&back) {
        assert_eq!(a.index, b.index);
    }
    assert_eq!(ev2.courses.len(), ev.courses.len());
}

#[test]
fn a_node_that_names_a_control_the_event_lacks_is_refused() {
    let (mut ev, v) = read_ppen_with_variations(&file("fork.ppen")).unwrap();
    ev.controls.retain(|c| c.code != "33");
    let r = write(&ev, &v.courses);
    assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{r:?}");
}
