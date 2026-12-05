// SPDX-License-Identifier: AGPL-3.0-or-later

//! The fork and loop graph of Purple Pen courses (ADR 0048).

use freemapper_course::model::{CourseNote, MAX_STOPS_PER_COURSE};
use freemapper_course::variation::{MAX_BRANCH_LETTERS, VariationError, Variations};
use freemapper_course::{RawEvent, read_ppen, read_ppen_with_variations};

fn file(path: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/courses/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn text(path: &str) -> String {
    String::from_utf8(file(path)).unwrap()
}

/// Replaces the whole line that holds `needle` with `with` (one element per line in the fixtures).
fn replace_line(src: &str, needle: &str, with: &str) -> String {
    let mut hit = 0;
    let out: Vec<String> = src
        .lines()
        .map(|l| {
            if l.contains(needle) {
                hit += 1;
                with.to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    assert_eq!(hit, 1, "{needle} must match one line");
    out.join("\n")
}

fn read(src: &str) -> (RawEvent, Variations) {
    read_ppen_with_variations(src.as_bytes()).unwrap()
}

/// `fork.ppen` with one line replaced; the body must be refused with `want` and `Plain` must still read.
fn refused_with(src: &str, want: VariationError) {
    let (ev, v) = read(src);
    assert!(v.courses.is_empty(), "{:?}", v.courses);
    assert_eq!(v.refused.len(), 1, "{:?}", v.refused);
    assert_eq!(v.refused[0].name, "Gabel");
    assert_eq!(v.refused[0].error, want);
    let names: Vec<_> = ev.courses.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Plain"]);
    assert!(ev.notes.contains(&CourseNote::Variations("Gabel".into())));
}

const CC2: &str = "<course-control id=\"2\" ";
const CC3: &str = "<course-control id=\"3\" ";
const LIST: &str = "<variation course-control=\"2\"/><variation course-control=\"3\"/>";

#[test]
fn read_ppen_is_unchanged() {
    let mut bodies: Vec<Vec<u8>> = ["fork.ppen", "loop.ppen"].iter().map(|f| file(f)).collect();
    for f in ["lincoln-park", "overlapper", "sampleevent8"] {
        bodies.push(file(&format!("ppen/{f}.ppen")));
    }
    // The inline bodies of tests/read_ppen.rs (`variations_left_out_and_noted` and the loop test).
    let wrap = |body: &str| {
        format!(
            "<course-scribe-event><event id=\"1\"><title>T</title>\
             <map kind=\"none\" scale=\"10000\"></map></event>{body}</course-scribe-event>"
        )
        .into_bytes()
    };
    bodies.push(wrap(
        "<control id=\"1\" kind=\"start\"><location x=\"0\" y=\"0\"/></control>\
         <control id=\"4\" kind=\"normal\"><code>34</code><location x=\"1\" y=\"0\"/></control>\
         <control id=\"6\" kind=\"normal\"><code>36</code><location x=\"1\" y=\"1\"/></control>\
         <control id=\"9\" kind=\"finish\"><location x=\"3\" y=\"0\"/></control>\
         <course id=\"1\" kind=\"normal\" order=\"1\"><name>Loop</name><first course-control=\"15\"/></course>\
         <course-control id=\"1\" control=\"1\"><next course-control=\"4\"/></course-control>\
         <course-control id=\"4\" control=\"4\" variation=\"loop\" variation-end=\"4\"><next course-control=\"5\"/>\
           <variation course-control=\"4\"/><variation course-control=\"25\"/></course-control>\
         <course-control id=\"25\" control=\"4\" variation=\"loop\" variation-end=\"4\"><next course-control=\"15\"/>\
           <variation course-control=\"4\"/><variation course-control=\"25\"/></course-control>\
         <course-control id=\"15\" control=\"6\"><next course-control=\"4\"/></course-control>\
         <course-control id=\"5\" control=\"9\"/>",
    ));
    // A `variation` value Purple Pen does not know.
    bodies.push(
        text("fork.ppen")
            .replace("variation=\"fork\"", "variation=\"A\"")
            .into_bytes(),
    );
    for b in &bodies {
        assert_eq!(
            read_ppen(b).unwrap(),
            read_ppen_with_variations(b).unwrap().0
        );
    }
}

#[test]
fn fork_and_loop_courses_are_read_as_variation_courses() {
    let (ev, v) = read(&text("fork.ppen"));
    assert!(v.refused.is_empty());
    assert_eq!(v.courses.len(), 1);
    assert_eq!(v.courses[0].name, "Gabel");
    assert_eq!(v.courses[0].id, Some(2));
    assert_eq!(v.courses[0].index, 1);
    assert_eq!(v.courses[0].print_scale_hint, Some(10000));
    assert!(ev.notes.contains(&CourseNote::Variations("Gabel".into())));
    let names: Vec<_> = ev.courses.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Plain"]);

    let (ev, v) = read(&text("loop.ppen"));
    assert!(v.refused.is_empty());
    assert_eq!(v.courses[0].name, "Schleife");
    assert_eq!(v.courses[0].index, 0);
    assert!(ev.courses.is_empty());
    assert!(
        ev.notes
            .contains(&CourseNote::Variations("Schleife".into()))
    );
}

#[test]
fn members_with_the_same_control_are_kept_apart() {
    // Course-controls 2 and 3 both use control 2.
    let (_, v) = read(&text("fork.ppen"));
    assert!(v.refused.is_empty());
    assert_eq!(v.courses.len(), 1);
}

#[test]
fn missing_variation_end() {
    let src = replace_line(
        &text("fork.ppen"),
        CC2,
        &format!(
            "<course-control id=\"2\" control=\"2\" variation=\"fork\"><next course-control=\"4\"/>{LIST}</course-control>"
        ),
    );
    refused_with(&src, VariationError::MissingEnd { id: 2 });
}

#[test]
fn member_without_branch_list() {
    let src = replace_line(
        &text("fork.ppen"),
        CC3,
        "<course-control id=\"3\" control=\"2\" variation=\"fork\" variation-end=\"7\"><next course-control=\"5\"/></course-control>",
    );
    refused_with(&src, VariationError::MissingBranches { id: 3 });
}

#[test]
fn branch_list_without_variation() {
    let src = replace_line(
        &text("fork.ppen"),
        "<course-control id=\"4\" ",
        "<course-control id=\"4\" control=\"3\"><next course-control=\"7\"/><variation course-control=\"2\"/></course-control>",
    );
    refused_with(&src, VariationError::BranchesWithoutVariation { id: 4 });
}

#[test]
fn unknown_variation_kind() {
    let src = text("fork.ppen").replace("variation=\"fork\"", "variation=\"split\"");
    refused_with(
        &src,
        VariationError::UnknownKind {
            id: 2,
            value: "split".into(),
        },
    );
}

#[test]
fn undefined_member() {
    let src = text("fork.ppen").replace(
        "<variation course-control=\"3\"/>",
        "<variation course-control=\"99\"/>",
    );
    refused_with(&src, VariationError::Undefined { id: 99 });
}

#[test]
fn members_disagree() {
    let src = replace_line(
        &text("fork.ppen"),
        CC3,
        &format!(
            "<course-control id=\"3\" control=\"2\" variation=\"fork\" variation-end=\"8\"><next course-control=\"5\"/>{LIST}</course-control>"
        ),
    );
    refused_with(&src, VariationError::Mismatch { id: 3 });
}

#[test]
fn branch_cycle() {
    let src = replace_line(
        &text("fork.ppen"),
        "<course-control id=\"4\" ",
        "<course-control id=\"4\" control=\"3\"><next course-control=\"4\"/></course-control>",
    );
    refused_with(&src, VariationError::Unreachable { id: 4 });
}

#[test]
fn branch_never_joins() {
    let src = replace_line(
        &text("fork.ppen"),
        "<course-control id=\"5\" ",
        "<course-control id=\"5\" control=\"4\"/>",
    );
    refused_with(&src, VariationError::Unreachable { id: 5 });
}

#[test]
fn cc_used_twice() {
    // Branch B runs through course-control 4, which branch A owns.
    let src = replace_line(
        &text("fork.ppen"),
        "<course-control id=\"5\" ",
        "<course-control id=\"5\" control=\"4\"><next course-control=\"4\"/></course-control>",
    );
    refused_with(&src, VariationError::UsedTwice { id: 4 });
}

#[test]
fn fifty_three_branches() {
    let n = MAX_BRANCH_LETTERS + 1;
    let ids: Vec<i64> = (100..100 + n as i64).collect();
    let list: String = ids
        .iter()
        .map(|i| format!("<variation course-control=\"{i}\"/>"))
        .collect();
    let mut ccs = String::new();
    for i in &ids {
        ccs.push_str(&format!(
            "<course-control id=\"{i}\" control=\"2\" variation=\"fork\" variation-end=\"7\">\
             <next course-control=\"7\"/>{list}</course-control>\n"
        ));
    }
    let src = text("fork.ppen").replace(
        "<next course-control=\"2\"/></course-control>\n  <course-control id=\"2\" ",
        "<next course-control=\"100\"/></course-control>\n  <course-control id=\"2x\" ",
    );
    // Drop the original members and put the long group in their place.
    let src = replace_line(&src, "<course-control id=\"2x\" ", &ccs);
    let src = replace_line(&src, CC3, "");
    let (ev, v) = read(&src);
    assert_eq!(v.refused.len(), 1, "{:?}", v.refused);
    assert_eq!(v.refused[0].error, VariationError::TooManyBranches);
    assert_eq!(ev.courses.len(), 1);
}

#[test]
fn score_course_with_fork() {
    let src = text("fork.ppen").replace(
        "<course id=\"2\" kind=\"normal\"",
        "<course id=\"2\" kind=\"score\"",
    );
    refused_with(&src, VariationError::Score);
}

#[test]
fn branch_control_without_location() {
    let src = replace_line(
        &text("fork.ppen"),
        "<control id=\"4\" ",
        "<control id=\"4\" kind=\"normal\"><code>33</code></control>",
    );
    refused_with(&src, VariationError::Control { id: 4 });
}

#[test]
fn a_walk_is_bounded_by_the_stop_limit() {
    // Branch A of the fork runs through more course-controls than a course may have.
    let n = MAX_STOPS_PER_COURSE + 2;
    let mut ccs = String::new();
    for i in 0..n {
        let next = if i + 1 == n { 7 } else { 1000 + i + 1 };
        ccs.push_str(&format!(
            "<course-control id=\"{}\" control=\"3\"><next course-control=\"{next}\"/></course-control>",
            1000 + i,
        ));
        ccs.push('\n');
    }
    let src = replace_line(
        &text("fork.ppen"),
        "<course-control id=\"4\" ",
        &format!(
            "<course-control id=\"4\" control=\"3\"><next course-control=\"1000\"/></course-control>\n{ccs}"
        ),
    );
    let (_, v) = read(&src);
    assert_eq!(v.refused.len(), 1, "{:?}", v.refused);
    assert_eq!(v.refused[0].error, VariationError::TooManyStops);
}
