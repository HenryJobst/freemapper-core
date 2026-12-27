// SPDX-License-Identifier: AGPL-3.0-or-later

//! Course parts: the part data of a `.ppen` and cutting a course at its map exchanges.

use std::collections::{BTreeMap, BTreeSet};

use freemapper_course::model::{Course, CourseFilter, MAX_TOTAL_TEXT_BYTES, RawPoint, Special};
use freemapper_course::{
    CourseError, PartData, RawEvent, course_parts, part_count, part_name, read_ppen,
    read_ppen_parts, share_part_specials, share_specials,
};

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/courses/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

fn event(name: &str) -> RawEvent {
    read_ppen(&fixture(name)).unwrap()
}

fn course<'a>(ev: &'a RawEvent, name: &str) -> &'a Course<RawPoint> {
    ev.courses.iter().find(|c| c.name == name).unwrap()
}

fn set(parts: &[u32]) -> BTreeSet<u32> {
    parts.iter().copied().collect()
}

fn cut(ev: &RawEvent, name: &str, show_finish: &[u32]) -> Vec<Course<RawPoint>> {
    course_parts(course(ev, name), &ev.controls, &set(show_finish))
}

fn codes(c: &Course<RawPoint>) -> Vec<&str> {
    c.stops.iter().map(|s| s.control.as_str()).collect()
}

fn names(parts: &[Course<RawPoint>]) -> Vec<&str> {
    parts.iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn cuts_at_a_control() {
    let ev = event("parts.ppen");
    let whole = course(&ev, "Wechsel");
    let parts = cut(&ev, "Wechsel", &[]);
    assert_eq!(names(&parts), ["Wechsel-1", "Wechsel-2"]);
    assert_eq!(codes(&parts[0]), ["STA1", "31", "32"]);
    assert_eq!(codes(&parts[1]), ["32", "33", "31", "FIN1"]);
    for p in &parts {
        assert_eq!(p.legs.len(), p.stops.len() - 1);
        let part = p.part.as_ref().unwrap();
        assert_eq!(part.course, "Wechsel");
        assert_eq!(part.count, 2);
        assert_eq!(part.controls, 4);
        assert_eq!(
            (p.id, p.length_m, p.climb_m, p.print_scale_hint),
            (whole.id, Some(2300.0), Some(55.0), Some(10000))
        );
    }
    let data: Vec<_> = parts
        .iter()
        .map(|p| {
            let part = p.part.as_ref().unwrap();
            (
                part.number,
                part.first_stop,
                p.first_control_number,
                part.ends_at_exchange,
                part.ends_with_flip,
            )
        })
        .collect();
    assert_eq!(data, [(1, 0, 1, true, false), (2, 2, 2, false, false)]);
    let legs: Vec<_> = parts.iter().flat_map(|p| p.legs.clone()).collect();
    assert_eq!(legs, whole.legs);
    assert_eq!(parts[0].legs[1].bends.len(), 1);
    assert_eq!(parts[1].legs[0].gaps, [(2.0, 3.0)]);
}

#[test]
fn cuts_at_a_point_of_its_own() {
    let ev = event("parts.ppen");
    let parts = cut(&ev, "Punkt", &[]);
    assert_eq!(codes(&parts[0]), ["STA1", "31", "32", "XCHG1"]);
    assert_eq!(codes(&parts[1]), ["XCHG1", "33", "FIN1"]);
    // Part 1 has the controls 1 and 2.
    assert_eq!(parts[1].first_control_number, 3);
    assert_eq!(parts[1].part.as_ref().unwrap().controls, 3);
}

#[test]
fn numbers_count_on_from_the_first_control_number_of_the_course() {
    let ev = event("parts.ppen");
    let mut whole = course(&ev, "Wechsel").clone();
    whole.first_control_number = 7;
    let parts = course_parts(&whole, &ev.controls, &BTreeSet::new());
    assert_eq!(
        parts
            .iter()
            .map(|p| p.first_control_number)
            .collect::<Vec<_>>(),
        [7, 8]
    );
}

#[test]
fn a_flip_is_marked() {
    let ev = event("parts.ppen");
    let flips: Vec<_> = cut(&ev, "Wende", &[])
        .iter()
        .map(|p| p.part.as_ref().unwrap().ends_with_flip)
        .collect();
    assert_eq!(flips, [true, false]);
}

#[test]
fn first_and_last_stop_cut_nothing() {
    let ev = event("parts.ppen");
    let rand = course(&ev, "Rand");
    assert!(rand.stops[0].kind.is_some() && rand.stops[2].kind.is_some());
    assert!(cut(&ev, "Rand", &[]).is_empty());
}

#[test]
fn a_score_course_is_not_cut() {
    let ev = event("parts.ppen");
    assert!(course(&ev, "Score").stops[2].kind.is_some());
    assert!(cut(&ev, "Score", &[]).is_empty());
}

#[test]
fn sampleevent8_exchanges_has_four_parts() {
    let ev = event("ppen/sampleevent8.ppen");
    let parts = cut(&ev, "Exchanges", &[]);
    assert_eq!(
        parts.iter().map(codes).collect::<Vec<_>>(),
        [
            vec!["STA1", "59", "53", "41"],
            vec!["41", "72", "47", "XCHG1"],
            vec!["XCHG1", "71", "77", "78", "43", "75"],
            vec!["75", "45", "80", "38", "FIN1"],
        ]
    );
    // Each part has the legs between its own stops, so together they are those of the course.
    let legs: Vec<_> = parts.iter().map(|p| p.legs.len()).collect();
    assert_eq!(legs, [3, 3, 5, 4]);
    let all: Vec<_> = parts.iter().flat_map(|p| p.legs.clone()).collect();
    assert_eq!(all, course(&ev, "Exchanges").legs);
    let flips: Vec<_> = parts
        .iter()
        .map(|p| p.part.as_ref().unwrap().ends_with_flip)
        .collect();
    assert_eq!(flips, [false, false, true, false]);
}

#[test]
fn show_finish_gives_the_finish_to_part_one() {
    let bytes = fixture("parts.ppen");
    let ev = read_ppen(&bytes).unwrap();
    let data = read_ppen_parts(&bytes).unwrap();
    assert_eq!(data.show_finish, BTreeMap::from([(1, set(&[1]))]));
    let whole = course(&ev, "Wechsel");
    let parts = course_parts(whole, &ev.controls, &data.show_finish[&1]);
    assert_eq!(
        parts[0].part.as_ref().unwrap().finish.as_ref(),
        whole.stops.last()
    );
    assert_eq!(parts[1].part.as_ref().unwrap().finish, None);
}

#[test]
fn no_finish_without_the_option_and_never_on_the_last_part() {
    let ev = event("parts.ppen");
    for p in cut(&ev, "Wechsel", &[]) {
        assert_eq!(p.part.unwrap().finish, None);
    }
    assert_eq!(
        cut(&ev, "Wechsel", &[1, 2])[1]
            .part
            .as_ref()
            .unwrap()
            .finish,
        None
    );
    // A course that does not end at a finish has none to show.
    let mut whole = course(&ev, "Wechsel").clone();
    whole.stops.pop();
    whole.legs.pop();
    let parts = course_parts(&whole, &ev.controls, &set(&[1]));
    assert_eq!(parts[0].part.as_ref().unwrap().finish, None);
}

#[test]
fn the_finish_of_a_part_counts_towards_its_points() {
    let ev = event("parts.ppen");
    let mut whole = course(&ev, "Wechsel").clone();
    whole.stops.last_mut().unwrap().circle_gaps = vec![(0.0, 10.0), (20.0, 30.0)];
    let parts = course_parts(&whole, &ev.controls, &set(&[1]));
    // One bend on part 1, and the two gaps of the finish it shows.
    assert_eq!(parts[0].points(), 3);
}

/// [`share_part_specials`] with the whole text budget of a file.
fn share(
    specials: &mut [Special<RawPoint>],
    data: &PartData,
    limits: &str,
    part: &Course<RawPoint>,
) {
    let mut left = MAX_TOTAL_TEXT_BYTES;
    share_part_specials(specials, data, limits, part, &mut left).unwrap();
}

#[test]
fn every_added_name_is_paid_from_the_text_budget() {
    let bytes = fixture("parts.ppen");
    let ev = read_ppen(&bytes).unwrap();
    let data = read_ppen_parts(&bytes).unwrap();
    let part = &cut(&ev, "Wechsel", &[])[0];
    // Part 1 is added to the water and to the text, not to the object for all courses.
    // A name costs its bytes and the `String` that holds them.
    let needed = 2 * ("Wechsel\u{1F}1".len() + size_of::<String>());
    let share_with = |mut left: usize| {
        let mut specials = ev.specials.clone();
        let result = share_part_specials(&mut specials, &data, "Wechsel", part, &mut left);
        (result, left, specials)
    };
    let (result, left, _) = share_with(needed);
    result.unwrap();
    assert_eq!(left, 0);
    let (result, _, specials) = share_with(needed - 1);
    assert!(matches!(result, Err(CourseError::Limit(_))), "{result:?}");
    // The first name fitted; the one that did not was not added.
    let added = specials
        .iter()
        .filter(|s| matches!(s.courses(), CourseFilter::Only(n) if n.len() > 1))
        .count();
    assert_eq!(added, 1);
}

#[test]
fn an_ordinary_event_stays_far_from_the_text_budget() {
    let ev = event("parts.ppen");
    let part = &cut(&ev, "Wechsel", &[])[0];
    // 50 parts, and 400 special objects that belong to the course: each part is added to each object.
    let object = ev.specials[1].clone();
    let mut specials = vec![object; 400];
    let mut left = MAX_TOTAL_TEXT_BYTES;
    for number in 1..=50 {
        let mut p = part.clone();
        p.part.as_mut().unwrap().number = number;
        share_part_specials(
            &mut specials,
            &PartData::default(),
            "Wechsel",
            &p,
            &mut left,
        )
        .unwrap();
    }
    assert!(
        specials
            .iter()
            .all(|s| matches!(s.courses(), CourseFilter::Only(n) if n.len() == 51))
    );
    assert!(left > MAX_TOTAL_TEXT_BYTES / 10 * 9, "{left}");
}

#[test]
fn part_count_agrees_with_course_parts() {
    let mut cut_courses = 0;
    for name in ["parts.ppen", "ppen/sampleevent8.ppen"] {
        let ev = event(name);
        for c in &ev.courses {
            let parts = course_parts(c, &ev.controls, &BTreeSet::new());
            assert_eq!(
                part_count(c, &ev.controls),
                parts.len().max(1),
                "{name} {}",
                c.name
            );
            cut_courses += usize::from(!parts.is_empty());
        }
    }
    assert_eq!(cut_courses, 4);
}

/// The names each special object of `ev` is limited to; `None` for all courses.
fn filters(ev: &RawEvent) -> Vec<Option<Vec<String>>> {
    ev.specials
        .iter()
        .map(|s| match s.courses() {
            CourseFilter::All => None,
            CourseFilter::Only(names) => Some(names.clone()),
        })
        .collect()
}

fn strings(names: &[&str]) -> Option<Vec<String>> {
    Some(names.iter().map(|n| n.to_string()).collect())
}

#[test]
fn filter_name_tells_a_part_from_a_course() {
    let ev = event("parts.ppen");
    assert_eq!(course(&ev, "Wechsel").filter_name(), "Wechsel");
    assert_eq!(cut(&ev, "Wechsel", &[])[1].filter_name(), "Wechsel\u{1F}2");
    assert_eq!(part_name("Wechsel", 2), "Wechsel-2");
}

#[test]
fn specials_follow_their_part() {
    let bytes = fixture("parts.ppen");
    let mut ev = read_ppen(&bytes).unwrap();
    let data = read_ppen_parts(&bytes).unwrap();
    assert_eq!(
        data.specials,
        BTreeMap::from([(0, BTreeMap::from([("Wechsel".to_string(), set(&[1]))]))])
    );
    let parts = cut(&ev, "Wechsel", &[]);
    for _ in 0..2 {
        for p in &parts {
            share(&mut ev.specials, &data, "Wechsel", p);
        }
    }
    assert_eq!(
        filters(&ev),
        [
            strings(&["Wechsel", "Wechsel\u{1F}1"]),
            strings(&["Wechsel", "Wechsel\u{1F}1", "Wechsel\u{1F}2"]),
            None,
        ]
    );
}

#[test]
fn a_part_of_a_variation_takes_the_limits_of_its_base_course() {
    let bytes = fixture("parts.ppen");
    let mut ev = read_ppen(&bytes).unwrap();
    let data = read_ppen_parts(&bytes).unwrap();
    let mut variation = course(&ev, "Wechsel").clone();
    variation.name = "Wechsel A".into();
    share_specials(&mut ev.specials, "Wechsel", "Wechsel A");
    for p in course_parts(&variation, &ev.controls, &BTreeSet::new()) {
        share(&mut ev.specials, &data, "Wechsel", &p);
    }
    assert_eq!(
        filters(&ev)[..2],
        [
            strings(&["Wechsel", "Wechsel A", "Wechsel A\u{1F}1"]),
            strings(&[
                "Wechsel",
                "Wechsel A",
                "Wechsel A\u{1F}1",
                "Wechsel A\u{1F}2"
            ]),
        ]
    );
}

#[test]
fn a_course_with_the_name_of_a_part_gets_nothing() {
    let bytes = fixture("parts.ppen");
    let mut ev = read_ppen(&bytes).unwrap();
    let data = read_ppen_parts(&bytes).unwrap();
    let parts = cut(&ev, "Wechsel", &[]);
    let plain = Course::<RawPoint> {
        name: "Wechsel-2".into(),
        ..Course::default()
    };
    share(&mut ev.specials, &data, "Wechsel", &parts[1]);
    // A whole course has no part, so it is given nothing either.
    share(&mut ev.specials, &data, "Wechsel-2", &plain);
    assert!(
        filters(&ev)
            .iter()
            .flatten()
            .all(|names| !names.iter().any(|n| n == &plain.name))
    );
    assert_eq!(plain.filter_name(), "Wechsel-2");
}

#[test]
fn read_ppen_gives_no_course_a_part() {
    let dir = format!("{}/tests/fixtures/courses", env!("CARGO_MANIFEST_DIR"));
    let mut read = 0;
    for dir in [dir.clone(), format!("{dir}/ppen")] {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "ppen") {
                let ev = read_ppen(&std::fs::read(&path).unwrap()).unwrap();
                assert!(ev.courses.iter().all(|c| c.part.is_none()), "{path:?}");
                read += 1;
            }
        }
    }
    assert!(read > 10);
}

/// The fixture with `from` replaced by `to`.
fn changed(from: &str, to: &str) -> PartData {
    let text = String::from_utf8(fixture("parts.ppen")).unwrap();
    assert!(text.contains(from));
    read_ppen_parts(text.replace(from, to).as_bytes()).unwrap()
}

#[test]
fn bad_part_values_are_ignored() {
    for bad in ["-1", "x", "", "4294967295"] {
        let data = changed(
            "<part-options part=\"0\"",
            &format!("<part-options part=\"{bad}\""),
        );
        assert!(data.show_finish.is_empty(), "{bad:?}");
        // The listing then has no part, so it limits nothing.
        let data = changed(
            "<course course=\"1\" part=\"0\"/>",
            &format!("<course course=\"1\" part=\"{bad}\"/>"),
        );
        assert!(data.specials.is_empty(), "{bad:?}");
    }
    let data = changed("show-finish=\"true\"", "show-finish=\"perhaps\"");
    assert!(data.show_finish.is_empty());
}

#[test]
fn the_last_of_repeated_part_options_counts() {
    let on = "<part-options part=\"0\" show-finish=\"true\"/>";
    let off = "<part-options part=\"0\" show-finish=\"false\"/>";
    let shown = |options: &str| changed(on, options).show_finish;
    assert!(shown(&format!("{on}{off}")).is_empty());
    assert!(shown(&format!("{on}<part-options part=\"0\"/>")).is_empty());
    assert_eq!(
        shown(&format!("{off}{on}")),
        BTreeMap::from([(1, set(&[1]))])
    );
    // Another part keeps what it says.
    let second = "<part-options part=\"1\" show-finish=\"true\"/>";
    assert_eq!(
        shown(&format!("{on}{second}{off}")),
        BTreeMap::from([(1, set(&[2]))])
    );
}

#[test]
fn a_course_listed_several_times_collects_its_parts() {
    let one = "<course course=\"1\" part=\"0\"/>";
    let data = changed(one, &format!("{one}<course course=\"1\" part=\"2\"/>"));
    assert_eq!(data.specials[&0]["Wechsel"], set(&[1, 3]));
    // A listing without a part lifts the limit, before or after one with a part.
    let none = "<course course=\"1\"/>";
    for both in [format!("{one}{none}"), format!("{none}{one}")] {
        assert!(changed(one, &both).specials.is_empty(), "{both}");
    }
}

#[test]
fn an_object_left_out_does_not_count() {
    let data = changed(
        "<special-object id=\"1\"",
        "<special-object id=\"9\" kind=\"hologram\"><location x=\"1\" y=\"1\"/></special-object>\
         <special-object id=\"1\"",
    );
    assert_eq!(data.specials.keys().copied().collect::<Vec<_>>(), [0]);
}

#[test]
fn a_broken_file_is_an_error() {
    let bytes = fixture("parts.ppen");
    assert!(read_ppen_parts(&bytes[..bytes.len() / 2]).is_err());
    assert!(read_ppen_parts(b"<other/>").is_err());
}
