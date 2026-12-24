// SPDX-License-Identifier: AGPL-3.0-or-later

//! The fork and loop graph of Purple Pen courses (ADR 0048).

use freemapper_course::model::{ControlKind, CourseNote, MAX_STOPS_PER_COURSE};
use std::collections::BTreeSet;

use freemapper_course::variation::{
    CodeError, MAX_BRANCH_LETTERS, MAX_SPLIT_DEPTH, MAX_VARIATIONS_LISTED, Shape, VariationCourse,
    VariationError, Variations, share_specials, variation_name,
};
use freemapper_course::{
    CourseFilter, RawEvent, RawPoint, Special, read_ppen, read_ppen_with_variations,
};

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

fn read(src: &str) -> (RawEvent, Variations) {
    read_ppen_with_variations(src.as_bytes()).unwrap()
}

/// One course-control of a generated event.
#[derive(Clone)]
struct Cc {
    id: i64,
    control: i64,
    next: Option<i64>,
    /// The `variation` attribute, the `variation-end` attribute and the `<variation>` entries.
    kind: Option<String>,
    end: Option<i64>,
    entries: Vec<String>,
}

fn cc(id: i64, control: i64, next: i64) -> Cc {
    Cc {
        id,
        control,
        next: (next != 0).then_some(next),
        kind: None,
        end: None,
        entries: Vec::new(),
    }
}

impl Cc {
    fn split(mut self, kind: &str, end: i64, members: &[i64]) -> Self {
        self.kind = Some(kind.into());
        self.end = Some(end);
        self.entries = members.iter().map(i64::to_string).collect();
        self
    }
    fn fork(self, end: i64, members: &[i64]) -> Self {
        self.split("fork", end, members)
    }
    fn lp(self, end: i64, members: &[i64]) -> Self {
        self.split("loop", end, members)
    }
    fn entries(mut self, entries: &[&str]) -> Self {
        self.entries = entries.iter().map(|e| e.to_string()).collect();
        self
    }
    fn no_end(mut self) -> Self {
        self.end = None;
        self
    }
    fn no_entries(mut self) -> Self {
        self.entries.clear();
        self
    }
    fn plain_with_entries(mut self) -> Self {
        self.kind = None;
        self.end = None;
        self.entries = vec!["2".into()];
        self
    }
}

/// A generated event: the course `Plain` (first) and the course `Gabel` that starts at the first course-control
/// of `ccs`. Controls 1 to 40 exist, control 1 is a start, the others carry the code `c<id>`.
#[derive(Clone)]
struct Doc {
    ccs: Vec<Cc>,
    /// Control ids that get no location.
    no_location: Vec<i64>,
    score: bool,
    /// Extra content of control 2.
    control_extra: String,
}

fn doc(ccs: Vec<Cc>) -> Doc {
    Doc {
        ccs,
        no_location: Vec::new(),
        score: false,
        control_extra: String::new(),
    }
}

impl Doc {
    fn xml(&self) -> String {
        let mut x = String::from(
            "<course-scribe-event><event id=\"1\"><title>T</title>\
             <map kind=\"none\" scale=\"10000\"></map></event>",
        );
        for id in 1..=40 {
            let kind = if id == 1 { "start" } else { "normal" };
            let loc = if self.no_location.contains(&id) {
                String::new()
            } else {
                format!("<location x=\"{id}\" y=\"0\"/>")
            };
            let extra = if id == 2 { &self.control_extra } else { "" };
            x.push_str(&format!(
                "<control id=\"{id}\" kind=\"{kind}\"><code>c{id}</code>{loc}{extra}</control>"
            ));
        }
        let kind = if self.score { "score" } else { "normal" };
        x.push_str(&format!(
            "<course id=\"1\" kind=\"normal\" order=\"1\"><name>Plain</name><first course-control=\"900\"/></course>\
             <course id=\"2\" kind=\"{kind}\" order=\"2\"><name>Gabel</name><first course-control=\"{}\"/></course>\
             <course-control id=\"900\" control=\"1\"><next course-control=\"901\"/></course-control>\
             <course-control id=\"901\" control=\"2\"/>",
            self.ccs[0].id
        ));
        for c in &self.ccs {
            x.push_str(&format!(
                "<course-control id=\"{}\" control=\"{}\"",
                c.id, c.control
            ));
            if let Some(k) = &c.kind {
                x.push_str(&format!(" variation=\"{k}\""));
            }
            if let Some(e) = c.end {
                x.push_str(&format!(" variation-end=\"{e}\""));
            }
            x.push('>');
            if let Some(n) = c.next {
                x.push_str(&format!("<next course-control=\"{n}\"/>"));
            }
            for e in &c.entries {
                x.push_str(&format!("<variation course-control=\"{e}\"/>"));
            }
            x.push_str("</course-control>");
        }
        x.push_str("</course-scribe-event>");
        x
    }

    fn read(&self) -> (RawEvent, Variations) {
        read_ppen_with_variations(self.xml().as_bytes()).unwrap()
    }

    /// `Gabel` is refused with `want` and `Plain` still reads.
    fn refused(&self, want: VariationError) {
        let (ev, v) = self.read();
        assert!(v.courses.is_empty(), "{:?}", v.courses);
        assert_eq!(v.refused.len(), 1, "{:?}", v.refused);
        assert_eq!(v.refused[0].name, "Gabel");
        assert_eq!(v.refused[0].error, want);
        let names: Vec<_> = ev.courses.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Plain"]);
        assert!(ev.notes.contains(&CourseNote::Variations("Gabel".into())));
    }

    /// `Gabel` reads as a variation course.
    fn accepted(&self) -> VariationCourse {
        let (_, mut v) = self.read();
        assert!(v.refused.is_empty(), "{:?}", v.refused);
        assert_eq!(v.courses.len(), 1);
        v.courses.remove(0)
    }

    fn edit(mut self, id: i64, f: impl FnOnce(Cc) -> Cc) -> Self {
        let at = self.ccs.iter().position(|c| c.id == id).unwrap();
        self.ccs[at] = f(self.ccs[at].clone());
        self
    }
}

/// The fork of `fork.ppen`: course-controls 2 and 3 (control 2) lead through 4 (control 3) or 5 (control 4) to
/// the join 7 (control 5), then 8 (control 6).
fn fork() -> Doc {
    doc(vec![
        cc(1, 1, 2),
        cc(2, 2, 4).fork(7, &[2, 3]),
        cc(3, 2, 5).fork(7, &[2, 3]),
        cc(4, 3, 7),
        cc(5, 4, 7),
        cc(7, 5, 8),
        cc(8, 6, 0),
    ])
}

/// The loop of `loop.ppen`: exit 3 (control 3), bodies 4, 5 and 6 through 8, 9 and 10, then 7.
fn lp3() -> Doc {
    let m = [3, 4, 5, 6];
    doc(vec![
        cc(1, 1, 2),
        cc(2, 2, 3),
        cc(3, 3, 7).lp(3, &m),
        cc(4, 3, 8).lp(3, &m),
        cc(5, 3, 9).lp(3, &m),
        cc(6, 3, 10).lp(3, &m),
        cc(8, 4, 3),
        cc(9, 5, 3),
        cc(10, 6, 3),
        cc(7, 7, 0),
    ])
}

/// `levels` forks inside each other: level k is a fork of the course-controls `100 + 3k` (its branch holds
/// level k+1) and `101 + 3k`, joining at `102 + 3k`.
fn nested(levels: i64) -> Doc {
    let mut ccs = vec![cc(1, 1, 100)];
    for k in 0..levels {
        let (a, b, j) = (100 + 3 * k, 101 + 3 * k, 102 + 3 * k);
        let inside = if k + 1 < levels { a + 3 } else { j };
        let after = if k == 0 { 99 } else { 102 + 3 * (k - 1) };
        ccs.push(cc(a, 2, inside).fork(j, &[a, b]));
        ccs.push(cc(b, 3, j).fork(j, &[a, b]));
        ccs.push(cc(j, 4, after));
    }
    ccs.push(cc(99, 5, 0));
    doc(ccs)
}

#[test]
fn read_ppen_is_unchanged() {
    let mut bodies: Vec<Vec<u8>> = ["fork.ppen", "loop.ppen", "pp-examples.ppen"]
        .iter()
        .map(|f| file(f))
        .collect();
    for f in [
        "lincoln-park",
        "overlapper",
        "sampleevent8",
        "variations",
        "relay",
        "gaffle",
    ] {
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
    fork()
        .edit(2, Cc::no_end)
        .refused(VariationError::MissingEnd { id: 2 });
}

#[test]
fn member_without_branch_list() {
    fork()
        .edit(3, Cc::no_entries)
        .refused(VariationError::MissingBranches { id: 3 });
}

#[test]
fn non_numeric_branch_entry() {
    fork()
        .edit(2, |c| c.entries(&["2", "x"]))
        .refused(VariationError::MissingBranches { id: 2 });
}

#[test]
fn branch_list_without_variation() {
    fork()
        .edit(4, Cc::plain_with_entries)
        .refused(VariationError::BranchesWithoutVariation { id: 4 });
}

#[test]
fn unknown_variation_kind() {
    let mut d = fork();
    for id in [2, 3] {
        d = d.edit(id, |mut c| {
            c.kind = Some("split".into());
            c
        });
    }
    d.refused(VariationError::UnknownKind {
        id: 2,
        value: "split".into(),
    });
}

#[test]
fn undefined_member() {
    fork()
        .edit(2, |c| c.entries(&["2", "99"]))
        .edit(3, |c| c.entries(&["2", "99"]))
        .refused(VariationError::Undefined { id: 99 });
}

#[test]
fn members_disagree() {
    fork()
        .edit(3, |c| c.fork(8, &[2, 3]))
        .refused(VariationError::Mismatch { id: 3 });
}

#[test]
fn a_member_claimed_by_two_groups() {
    // A second fork at course-control 4 lists member 3 too, whose own list says otherwise.
    fork()
        .edit(4, |c| c.fork(7, &[4, 3]))
        .refused(VariationError::Mismatch { id: 3 });
}

#[test]
fn fork_whose_join_is_a_member() {
    fork()
        .edit(2, |c| c.fork(3, &[2, 3]))
        .edit(3, |c| c.fork(3, &[2, 3]))
        .refused(VariationError::Mismatch { id: 2 });
}

#[test]
fn branch_cycle() {
    fork()
        .edit(4, |mut c| {
            c.next = Some(4);
            c
        })
        .refused(VariationError::Unreachable { id: 4 });
}

#[test]
fn branch_never_joins() {
    fork()
        .edit(5, |mut c| {
            c.next = None;
            c
        })
        .refused(VariationError::Unreachable { id: 5 });
}

#[test]
fn cc_used_twice() {
    // Branch B runs through course-control 4, which branch A owns.
    fork()
        .edit(5, |mut c| {
            c.next = Some(4);
            c
        })
        .refused(VariationError::UsedTwice { id: 4 });
}

#[test]
fn fifty_three_branches() {
    let ids: Vec<i64> = (100..100 + MAX_BRANCH_LETTERS as i64 + 1).collect();
    let mut ccs = vec![cc(1, 1, 100)];
    ccs.extend(ids.iter().map(|&i| cc(i, 2, 7).fork(7, &ids)));
    ccs.push(cc(7, 5, 0));
    doc(ccs).refused(VariationError::TooManyBranches);
    // Fifty-two are the most a course has letters for.
    let ids: Vec<i64> = (100..100 + MAX_BRANCH_LETTERS as i64).collect();
    let mut ccs = vec![cc(1, 1, 100)];
    ccs.extend(ids.iter().map(|&i| cc(i, 2, 7).fork(7, &ids)));
    ccs.push(cc(7, 5, 0));
    doc(ccs).accepted();
}

#[test]
fn score_course_with_fork() {
    let mut d = fork();
    d.score = true;
    d.refused(VariationError::Score);
}

#[test]
fn branch_control_without_location() {
    let mut d = fork();
    d.no_location = vec![4];
    d.refused(VariationError::Control { id: 4 });
}

#[test]
fn a_walk_is_bounded_by_the_stop_limit() {
    // Branch A of the fork runs through more course-controls than a course may have.
    let n = MAX_STOPS_PER_COURSE as i64 + 2;
    let mut d = fork().edit(4, |mut c| {
        c.next = Some(1000);
        c
    });
    for i in 0..n {
        d.ccs
            .push(cc(1000 + i, 3, if i + 1 == n { 7 } else { 1001 + i }));
    }
    d.refused(VariationError::TooManyStops);
}

#[test]
fn loop_whose_exit_is_not_the_trunk() {
    let m = [3, 4, 5, 6];
    let mut d = lp3();
    for id in [3, 4, 5, 6] {
        d = d.edit(id, |c| c.lp(7, &m));
    }
    d.refused(VariationError::Mismatch { id: 3 });
}

#[test]
fn trunk_arriving_at_a_loop_body() {
    lp3()
        .edit(2, |mut c| {
            c.next = Some(4);
            c
        })
        .refused(VariationError::Mismatch { id: 4 });
}

#[test]
fn loop_body_that_never_returns() {
    lp3()
        .edit(9, |mut c| {
            c.next = None;
            c
        })
        .refused(VariationError::Unreachable { id: 9 });
}

#[test]
fn loop_without_a_body() {
    lp3()
        .edit(3, |c| c.lp(3, &[3]))
        .refused(VariationError::MissingBranches { id: 3 });
}

#[test]
fn nesting_beyond_the_depth_limit_is_too_deep_and_below_it_unverified() {
    // A fork inside a fork is what Purple Pen's samples show (relay.ppen `NestedBranch`); a third level is not.
    assert_eq!(nested(2).accepted().index, 1);
    nested(MAX_SPLIT_DEPTH as i64).refused(VariationError::Unverified {
        shape: Shape::DeepNesting,
    });
    nested(MAX_SPLIT_DEPTH as i64 + 1).refused(VariationError::TooDeep);
}

#[test]
fn nested_splits_are_valid() {
    // A fork inside branch A of the fork: group {4, 11} between 4 and 12.
    let d = fork().edit(4, |c| c.fork(12, &[4, 11])).edit(4, |mut c| {
        c.next = Some(13);
        c
    });
    let mut d = d;
    d.ccs.push(cc(11, 8, 14).fork(12, &[4, 11]));
    d.ccs.push(cc(13, 9, 12));
    d.ccs.push(cc(14, 10, 12));
    d.ccs.push(cc(12, 11, 7));
    d.accepted();
    // A fork in a loop body.
    let mut d = lp3().edit(8, |c| c.fork(15, &[8, 16]));
    d.ccs.push(cc(16, 12, 17).fork(15, &[8, 16]));
    d.ccs.push(cc(17, 13, 15));
    d.ccs.push(cc(15, 14, 3));
    d = d.edit(8, |mut c| {
        c.next = Some(15);
        c
    });
    d.accepted();
}

#[test]
fn a_course_over_the_variation_budget_is_refused_not_the_file() {
    // Control 2 has the most circle gaps a control may have; 300 stops of it need three million points, the
    // variation courses of one file share two million. `Klein` comes first in course order and still reads.
    let mut d = fork().edit(4, |mut c| {
        c.next = Some(1000);
        c
    });
    for i in 0..300 {
        d.ccs
            .push(cc(1000 + i, 2, if i == 299 { 7 } else { 1001 + i }));
    }
    d.control_extra = format!(
        "<circle-gaps scale=\"15000\">{}</circle-gaps>",
        vec!["1:2"; 10_000].join(",")
    );
    let klein = "<course id=\"3\" kind=\"normal\" order=\"1\"><name>Klein</name><first course-control=\"499\"/></course>\
        <course-control id=\"499\" control=\"1\"><next course-control=\"500\"/></course-control>\
        <course-control id=\"500\" control=\"3\" variation=\"fork\" variation-end=\"503\"><next course-control=\"503\"/>\
          <variation course-control=\"500\"/><variation course-control=\"501\"/></course-control>\
        <course-control id=\"501\" control=\"3\" variation=\"fork\" variation-end=\"503\"><next course-control=\"503\"/>\
          <variation course-control=\"500\"/><variation course-control=\"501\"/></course-control>\
        <course-control id=\"503\" control=\"4\"/>";
    let xml = d.xml().replace(
        "</course-scribe-event>",
        &format!("{klein}</course-scribe-event>"),
    );
    // A refused course leaves the shared variation budget partly spent, so a later variation course of the
    // same file can be refused too (deterministically). `read_ppen_with_variations` may thus use up to a
    // second budget next to the one of `read_ppen`.
    let (ev, v) = read(&xml);
    let names: Vec<_> = v.courses.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Klein"]);
    assert_eq!(v.refused.len(), 1, "{:?}", v.refused);
    assert_eq!(v.refused[0].name, "Gabel");
    assert_eq!(v.refused[0].error, VariationError::TooLarge);
    let plain: Vec<_> = ev.courses.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(plain, ["Plain"]);
    assert_eq!(read_ppen(xml.as_bytes()).unwrap(), ev);
}

// ---- Count, letters and codes (Task 2). Purple Pen's samples and expected strings are the oracle:
// commit bcd20c43c15a1f7746c68fa1ea9c881228ea5aee, see tests/fixtures/courses/ppen/README.md.

/// The variation course `name` of the fixture `path`; the file refuses no course.
fn course_of(path: &str, name: &str) -> VariationCourse {
    let (_, v) = read_ppen_with_variations(&file(path)).unwrap();
    assert!(v.refused.is_empty(), "{path}: {:?}", v.refused);
    v.courses
        .into_iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("{path} has no variation course {name}"))
}

/// The distinct codes of a relay baseline of Purple Pen (`Team n: \t\t<code>\t<code>…` per line).
fn baseline(name: &str) -> BTreeSet<String> {
    text(&format!("ppen/relay/{name}.txt"))
        .lines()
        .flat_map(|l| l.split('\t').skip(1))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect()
}

/// A loop of `m` bodies around course-control 3 (control 3); body i runs through one more control.
fn loop_of(m: i64) -> Doc {
    let members: Vec<i64> = std::iter::once(3).chain(100..100 + m).collect();
    let mut ccs = vec![cc(1, 1, 2), cc(2, 2, 3), cc(3, 3, 999).lp(3, &members)];
    for i in 0..m {
        ccs.push(cc(100 + i, 3, 200 + i).lp(3, &members));
        ccs.push(cc(200 + i, 4 + i % 30, 3));
    }
    ccs.push(cc(999, 35, 0));
    doc(ccs)
}

/// A fork of two (A, B) and then a loop of three (C, D, E).
fn fork_then_loop() -> Doc {
    let m = [30, 31, 32, 33];
    doc(vec![
        cc(1, 1, 2),
        cc(2, 2, 4).fork(7, &[2, 3]),
        cc(3, 2, 5).fork(7, &[2, 3]),
        cc(4, 3, 7),
        cc(5, 4, 7),
        cc(7, 5, 30),
        cc(30, 6, 99).lp(30, &m),
        cc(31, 6, 41).lp(30, &m),
        cc(32, 6, 42).lp(30, &m),
        cc(33, 6, 43).lp(30, &m),
        cc(41, 7, 30),
        cc(42, 8, 30),
        cc(43, 9, 30),
        cc(99, 10, 0),
    ])
}

/// `QueryEventTests.GetAllVariations` (src/PurplePen_Tests/PurplePen/QueryEventTests.cs, lines 2070-2111):
/// every code of `Course 1` in `variations.ppen`, sorted.
const PURPLE_PEN_COURSE_1: [&str; 37] = [
    "ACDEFH", "ACDEFI", "ACDEFJ", "ACDEGH", "ACDEGI", "ACDEGJ", "ACEFDH", "ACEFDI", "ACEFDJ",
    "ACEGDH", "ACEGDI", "ACEGDJ", "ADCEFH", "ADCEFI", "ADCEFJ", "ADCEGH", "ADCEGI", "ADCEGJ",
    "ADEFCH", "ADEFCI", "ADEFCJ", "ADEGCH", "ADEGCI", "ADEGCJ", "AEFCDH", "AEFCDI", "AEFCDJ",
    "AEFDCH", "AEFDCI", "AEFDCJ", "AEGCDH", "AEGCDI", "AEGCDJ", "AEGDCH", "AEGDCI", "AEGDCJ", "B",
];

#[test]
fn count_follows_purple_pen() {
    assert_eq!(course_of("fork.ppen", "Gabel").count(), 2);
    assert_eq!(course_of("loop.ppen", "Schleife").count(), 6);
    assert_eq!(fork_then_loop().accepted().count(), 12);
    // The plan expected 2 × (3! × 2) × 3 = 72; Purple Pen's list has 37: the loop and the fork H, I, J lie
    // inside branch A (the fork at course-control 9 joins at 10, the join of the first fork), so 3! × 2 × 3 + 1.
    assert_eq!(course_of("pp-examples.ppen", "Course 1").count(), 37);
    assert_eq!(course_of("ppen/variations.ppen", "Course 1").count(), 37);
    assert_eq!(course_of("ppen/variations.ppen", "SimpleForks").count(), 4);
    // `RelayVariationsTests.PossiblePaths` (RelayVariationsTests.cs, lines 60-75).
    for (name, n) in [
        ("TwoWayBranch", 2),
        ("DoubleBranch", 6),
        ("ThreeLoop", 6),
        ("Course 1", 37),
    ] {
        assert_eq!(course_of("ppen/relay.ppen", name).count(), n, "{name}");
    }
    assert_eq!(loop_of(8).accepted().count(), 40_320);
    assert_eq!(loop_of(20).accepted().count(), 2_432_902_008_176_640_000);
    assert_eq!(loop_of(21).accepted().count(), u64::MAX);
}

#[test]
fn letters_follow_purple_pen() {
    // `QueryEventTests.GetVariationString` (QueryEventTests.cs, lines 2045-2063): the path
    // 2, 27, 30, 26, 25, 4, 28 is `AEFDCI` (the one path Purple Pen's own test pins, in `variations.ppen`; the
    // `pp-examples.ppen` copy is the same course). The path of `ACDEFH` follows from the same letters (A 2, B 24;
    // loop C 25, D 26, E 27; F 30, G 21; H 9, I 28, J 29); Purple Pen's tests give it only as a code.
    for path in ["ppen/variations.ppen", "pp-examples.ppen"] {
        let c = course_of(path, "Course 1");
        assert_eq!(
            c.variation_path("AEFDCI").unwrap(),
            [2, 27, 30, 26, 25, 4, 28],
            "{path}"
        );
        assert_eq!(
            c.variation_path("ACDEFH").unwrap(),
            [2, 25, 26, 27, 30, 4, 9],
            "{path}"
        );
        assert_eq!(c.variation_path("B").unwrap(), [24], "{path}");
    }
    // A fork in each branch of a fork (relay.ppen `NestedBranch`): the other member's branch is walked
    // first, so its fork takes C and D before the arriving branch's fork takes E, F and G.
    // What Purple Pen pins here is the set of codes (`relay/nestedbranches.txt`, checked in
    // `relay_baselines_name_existing_codes`). The paths below are what the rule gives for those codes
    // (course-control ids of `relay.ppen`); no Purple Pen test states them.
    let c = course_of("ppen/relay.ppen", "NestedBranch");
    assert_eq!(c.variation_path("AE").unwrap(), [101, 102]);
    assert_eq!(c.variation_path("BC").unwrap(), [98, 99]);
    assert_eq!(c.variation_path("BD").unwrap(), [98, 111]);
    // Two forks in sequence inside a branch (gaffle.ppen `Nested Fixed`). Pinned by Purple Pen: the 15 codes
    // of `relay/fixedinnnerbranch.txt`. The paths follow from the rule, as above.
    let c = course_of("ppen/gaffle.ppen", "Nested Fixed");
    assert_eq!(c.variation_path("CEGI").unwrap(), [121, 119, 117, 116]);
    assert_eq!(c.variation_path("AD").unwrap(), [96, 118]);
}

#[test]
fn codes_equal_purple_pen_list() {
    let c = course_of("ppen/variations.ppen", "Course 1");
    let codes = c.codes().unwrap();
    assert_eq!(codes, PURPLE_PEN_COURSE_1);
    assert_eq!(c.count(), codes.len() as u64);
    assert_eq!(c.first_codes(10), codes[..10]);
    assert_eq!(c.first_codes(100), codes);
    assert!(c.first_codes(0).is_empty());
    // `QueryEventTests.GetDesignatorsFromVariationChoices` (lines 2181-2238) picks AC, AD, BC and BD.
    let c = course_of("ppen/variations.ppen", "SimpleForks");
    assert_eq!(c.codes().unwrap(), ["AC", "AD", "BC", "BD"]);
    // Two forks, then a loop.
    let c = fork_then_loop().accepted();
    assert_eq!(c.first_codes(3), ["ACDE", "ACED", "ADCE"]);
    assert_eq!(c.variation_path("BEDC").unwrap(), [3, 33, 32, 31, 30]);
}

#[test]
fn relay_baselines_name_existing_codes() {
    // Each baseline of `RelayVariationsTests` (GenerateAssignment1 to 6, FixedBranches1, 6 and 9) assigns
    // every variation of its course at least once, so its distinct codes are exactly the course's codes.
    for (base, path, name, n) in [
        ("twowayfork", "relay", "TwoWayBranch", 2),
        ("threeloop", "relay", "ThreeLoop", 6),
        ("doublebranch", "relay", "DoubleBranch", 6),
        ("loopwithbranches", "relay", "LoopWithBranches", 24),
        ("nestedbranches", "relay", "NestedBranch", 5),
        ("complexuneven", "relay", "Course 1", 37),
        ("twowayfixed", "relay", "ThreeWayBranch", 3),
        ("fivewayfixed", "relay", "FiveWay", 5),
        ("fixedinnnerbranch", "gaffle", "Nested Fixed", 15),
    ] {
        let c = course_of(&format!("ppen/{path}.ppen"), name);
        let want = baseline(base);
        assert_eq!(want.len(), n, "{base}");
        for code in &want {
            assert!(c.variation_path(code).is_ok(), "{base}: {code}");
        }
        let got: BTreeSet<String> = c.codes().unwrap().into_iter().collect();
        assert_eq!(got, want, "{base}");
        assert_eq!(c.count(), n as u64, "{base}");
    }
}

#[test]
fn loop_of_eight_counts_without_enumerating() {
    let c = loop_of(8).accepted();
    assert_eq!(
        c.codes(),
        Err(CodeError::TooMany {
            course: "Gabel".into(),
            count: 40_320,
            cap: MAX_VARIATIONS_LISTED,
        })
    );
    assert_eq!(MAX_VARIATIONS_LISTED, 5_000);
    assert_eq!(
        c.first_codes(10),
        [
            "ABCDEFGH", "ABCDEFHG", "ABCDEGFH", "ABCDEGHF", "ABCDEHFG", "ABCDEHGF", "ABCDFEGH",
            "ABCDFEHG", "ABCDFGEH", "ABCDFGHE",
        ]
    );
    // A preview is capped like a list.
    let preview = c.first_codes(usize::MAX);
    assert_eq!(preview.len(), MAX_VARIATIONS_LISTED);
    assert_eq!(c.first_codes(MAX_VARIATIONS_LISTED + 1), preview);
    // A loop of 21 has more orders than u64 holds; listing still refuses at once.
    let c = loop_of(21).accepted();
    assert!(matches!(
        c.codes(),
        Err(CodeError::TooMany {
            count: u64::MAX,
            ..
        })
    ));
    assert_eq!(c.first_codes(1), ["ABCDEFGHIJKLMNOPQRSTU"]);
}

#[test]
fn unknown_codes_are_refused() {
    let c = course_of("loop.ppen", "Schleife");
    assert_eq!(c.variation_path("BCA").unwrap(), [5, 6, 4, 3]);
    for code in ["Z", "abc", "AB", "ABCA", "AAB", ""] {
        assert_eq!(
            c.variation_path(code),
            Err(CodeError::Unknown {
                course: "Schleife".into(),
                code: code.into(),
            }),
            "{code:?}"
        );
    }
    // A letter of another group in the place of the fork's.
    assert!(matches!(
        fork_then_loop().accepted().variation_path("CADE"),
        Err(CodeError::Unknown { .. })
    ));
}

#[test]
fn every_purple_pen_sample_course_reads() {
    for (path, names) in [
        ("ppen/variations.ppen", &["Course 1", "SimpleForks"][..]),
        (
            "ppen/relay.ppen",
            // In course order (`order` attribute), as the reader keeps it.
            &[
                "Course 1",
                "TwoWayBranch",
                "ThreeWayBranch",
                "NestedBranch",
                "DoubleBranch",
                "ThreeLoop",
                "LoopWithBranches",
                "FiveWay",
            ][..],
        ),
        ("ppen/gaffle.ppen", &["Nested Fixed"][..]),
    ] {
        let (_, v) = read_ppen_with_variations(&file(path)).unwrap();
        assert!(v.refused.is_empty(), "{path}: {:?}", v.refused);
        let got: Vec<_> = v.courses.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(got, names, "{path}");
    }
}

#[test]
fn shapes_no_sample_shows_are_refused() {
    // A loop inside a loop body: course-control 8 of the loop's first body becomes a loop of its own.
    let m = [8, 16];
    let mut d = lp3().edit(8, |c| c.lp(8, &m));
    d.ccs.push(cc(16, 12, 17).lp(8, &m));
    d.ccs.push(cc(17, 13, 8));
    d = d.edit(8, |mut c| {
        c.next = Some(3);
        c
    });
    d.clone().refused(VariationError::Unverified {
        shape: Shape::LoopInLoopBody,
    });
    // The first shape on the walk is the one named: the outer loop ends the course, then its body holds
    // a loop.
    d.edit(3, |mut c| {
        c.next = None;
        c
    })
    .refused(VariationError::Unverified {
        shape: Shape::LoopAtEnd,
    });

    // A fork inside a fork inside a loop body.
    let mut d = lp3().edit(8, |c| c.fork(15, &[8, 16]));
    d.ccs.push(cc(16, 12, 18).fork(15, &[8, 16]));
    d.ccs.push(cc(18, 13, 17).fork(17, &[18, 19]));
    d.ccs.push(cc(19, 14, 17).fork(17, &[18, 19]));
    d.ccs.push(cc(17, 15, 15));
    d.ccs.push(cc(15, 16, 3));
    d = d.edit(8, |mut c| {
        c.next = Some(15);
        c
    });
    d.refused(VariationError::Unverified {
        shape: Shape::SplitInForkInLoopBody,
    });

    // Two forks one after the other in one loop body.
    let mut d = lp3().edit(8, |c| c.fork(15, &[8, 16]));
    d.ccs.push(cc(16, 12, 15).fork(15, &[8, 16]));
    d.ccs.push(cc(15, 13, 20).fork(21, &[15, 20]));
    d.ccs.push(cc(20, 14, 21).fork(21, &[15, 20]));
    d.ccs.push(cc(21, 16, 3));
    d = d
        .edit(8, |mut c| {
            c.next = Some(15);
            c
        })
        .edit(15, |mut c| {
            c.next = Some(21);
            c
        });
    d.refused(VariationError::Unverified {
        shape: Shape::TwoForksInLoopBody,
    });

    // A loop whose exit is the last course-control.
    lp3()
        .edit(3, |mut c| {
            c.next = None;
            c
        })
        .refused(VariationError::Unverified {
            shape: Shape::LoopAtEnd,
        });
}

/// Forks one after the other, of `sizes` members each; fork k uses course-controls `100k + i`, joins at
/// `100k + 99` and that join is the next fork's first member (or the finish).
fn forks_in_sequence(sizes: &[i64]) -> Doc {
    let mut ccs = vec![cc(1, 1, 100)];
    for (k, &n) in sizes.iter().enumerate() {
        let base = 100 * (k as i64 + 1);
        let join = if k + 1 < sizes.len() {
            base + 100
        } else {
            9999
        };
        let members: Vec<i64> = (base..base + n).collect();
        for &m in &members {
            ccs.push(cc(m, 2 + k as i64, join).fork(join, &members));
        }
    }
    ccs.push(cc(9999, 39, 0));
    doc(ccs)
}

#[test]
fn listing_stops_at_the_cap_and_sorts_past_z_without_case() {
    // 5 × 5 × 5 × 5 × 8 = 5,000 variations: listed. Letters A to Z, then a and b for the last fork.
    let c = forks_in_sequence(&[5, 5, 5, 5, 8]).accepted();
    assert_eq!(c.count(), MAX_VARIATIONS_LISTED as u64);
    let codes = c.codes().unwrap();
    assert_eq!(codes.len(), MAX_VARIATIONS_LISTED);
    // `a` sorts as `A`, before `U`; letter order puts it after `Z`.
    assert_eq!(codes[..3], ["AFKPa", "AFKPb", "AFKPU"]);
    assert_eq!(c.first_codes(3), ["AFKPU", "AFKPV", "AFKPW"]);
    assert_eq!(
        c.variation_path("AFKPb").unwrap(),
        [100, 200, 300, 400, 507]
    );
    assert!(matches!(
        c.variation_path("AFKPB"),
        Err(CodeError::Unknown { .. })
    ));
    // One more branch: 5,625 variations, refused.
    let c = forks_in_sequence(&[5, 5, 5, 5, 9]).accepted();
    assert!(matches!(
        c.codes(),
        Err(CodeError::TooMany { count: 5_625, .. })
    ));
}

#[test]
fn codes_that_differ_only_in_case_keep_byte_order() {
    // A fork of 28: `A`/`a` and `B`/`b` compare equal without case; the upper-case one comes first.
    let c = forks_in_sequence(&[28]).accepted();
    let codes = c.codes().unwrap();
    assert_eq!(codes[..5], ["A", "a", "B", "b", "C"]);
    assert_eq!(codes.last().map(String::as_str), Some("Z"));
    assert_eq!(c.variation_path("a").unwrap(), [126]);
    assert_eq!(c.variation_path("A").unwrap(), [100]);
}

/// `Gabel` is a fork whose branch A passes controls 2, 3 (with a number position) and 5; `Gabel A` is the
/// plain course with the same stops. The leg from control 3 to 5 bends and is flagged, control 5 has circle
/// gaps, course-controls 4 (a branch control) and 7 (the join) are map exchanges that flip the map, control 7
/// is a map exchange of its own kind between the join and the finish (its legs are marked routes by Purple
/// Pen's rule), and the finish has the symbol 14.1.
fn fork_and_its_plain_twin() -> String {
    "<course-scribe-event><event id=\"1\"><title>T</title><map kind=\"none\" scale=\"10000\"></map></event>\
     <control id=\"1\" kind=\"start\"><location x=\"0\" y=\"0\"/></control>\
     <control id=\"2\" kind=\"normal\"><code>31</code><location x=\"10\" y=\"0\"/></control>\
     <control id=\"3\" kind=\"normal\"><code>32</code><location x=\"20\" y=\"10\"/></control>\
     <control id=\"4\" kind=\"normal\"><code>33</code><location x=\"20\" y=\"-10\"/></control>\
     <control id=\"5\" kind=\"normal\"><code>34</code><location x=\"30\" y=\"0\"/>\
       <circle-gaps scale=\"10000\">10:20</circle-gaps></control>\
     <control id=\"6\" kind=\"finish\"><location x=\"40\" y=\"0\"/><description box=\"all\" iof-2004-ref=\"14.1\"/></control>\
     <control id=\"7\" kind=\"map-exchange\"><location x=\"35\" y=\"0\"/></control>\
     <leg id=\"1\" start-control=\"3\" end-control=\"5\"><flagging kind=\"all\"/>\
       <bends><location x=\"25\" y=\"9\"/></bends></leg>\
     <leg id=\"2\" start-control=\"2\" end-control=\"3\"><flagging kind=\"end-part\" x=\"15\" y=\"5\"/>\
       <bends><location x=\"15\" y=\"5\"/></bends></leg>\
     <course id=\"1\" kind=\"normal\" order=\"1\"><name>Gabel</name><secondary-title>Zwei</secondary-title>\
       <first course-control=\"1\" control-number=\"4\"/>\
       <options print-scale=\"10000\" load=\"90\" hide-from-reports=\"true\"/></course>\
     <course id=\"2\" kind=\"normal\" order=\"2\"><name>Gabel A</name><secondary-title>Zwei</secondary-title>\
       <first course-control=\"101\" control-number=\"4\"/>\
       <options print-scale=\"10000\" load=\"90\" hide-from-reports=\"true\"/></course>\
     <course-control id=\"1\" control=\"1\"><next course-control=\"2\"/></course-control>\
     <course-control id=\"2\" control=\"2\" variation=\"fork\" variation-end=\"7\"><next course-control=\"4\"/>\
       <variation course-control=\"2\"/><variation course-control=\"3\"/></course-control>\
     <course-control id=\"3\" control=\"2\" variation=\"fork\" variation-end=\"7\"><next course-control=\"5\"/>\
       <variation course-control=\"2\"/><variation course-control=\"3\"/></course-control>\
     <course-control id=\"4\" control=\"3\" map-exchange=\"true\" map-flip=\"true\"><next course-control=\"7\"/><number-location x=\"1\" y=\"2\"/></course-control>\
     <course-control id=\"5\" control=\"4\"><next course-control=\"7\"/></course-control>\
     <course-control id=\"7\" control=\"5\" map-exchange=\"true\" map-flip=\"true\"><next course-control=\"9\"/></course-control>\
     <course-control id=\"9\" control=\"7\"><next course-control=\"8\"/></course-control>\
     <course-control id=\"8\" control=\"6\"/>\
     <course-control id=\"101\" control=\"1\"><next course-control=\"102\"/></course-control>\
     <course-control id=\"102\" control=\"2\"><next course-control=\"103\"/></course-control>\
     <course-control id=\"103\" control=\"3\" map-exchange=\"true\" map-flip=\"true\"><next course-control=\"104\"/><number-location x=\"1\" y=\"2\"/></course-control>\
     <course-control id=\"104\" control=\"5\" map-exchange=\"true\" map-flip=\"true\"><next course-control=\"106\"/></course-control>\
     <course-control id=\"106\" control=\"7\"><next course-control=\"105\"/></course-control>\
     <course-control id=\"105\" control=\"6\"/>\
     </course-scribe-event>"
        .to_string()
}

#[test]
fn expanded_course_equals_plain_course_with_its_path() {
    let (ev, v) = read(&fork_and_its_plain_twin());
    assert!(v.refused.is_empty(), "{:?}", v.refused);
    let plain = ev.courses.iter().find(|c| c.name == "Gabel A").unwrap();
    // Not a vacuous comparison: the twin has the details the expansion must carry over.
    assert_eq!(plain.stops.len(), 6);
    assert_eq!(plain.stops[2].kind, Some(ControlKind::MapExchange));
    assert!(plain.stops[2].map_flip && plain.stops[3].map_flip);
    // Marked by flagging (3 to 5), by the exchange (5 to 7) and by the finish symbol (7 to 6).
    let marked: Vec<_> = plain.legs.iter().map(|l| l.marked_route).collect();
    assert_eq!(marked, [false, false, true, true, true]);
    assert!(plain.stops[2].number_text_at.is_some());
    assert!(plain.legs[2].marked_route);
    assert_eq!(plain.legs[2].bends.len(), 1);
    assert!(!plain.stops[3].circle_gaps.is_empty());
    assert_eq!(plain.secondary_title.as_deref(), Some("Zwei"));
    // The course data and the flag part are on the plain twin, so the equality below holds only if the
    // expansion carries them over.
    assert_eq!(plain.load, Some(90));
    assert!(plain.hide_from_reports);
    assert_eq!(plain.first_control_number, 4);
    assert_eq!(
        plain.legs[1].flag_part.map(|p| p.kind),
        Some(freemapper_course::LegFlagKind::End)
    );
    let got = v.courses[0].expand("A").unwrap();
    assert_eq!(got.family.as_deref(), Some("Gabel"));
    assert_eq!(got.id, Some(1));
    let mut want = plain.clone();
    want.id = got.id;
    want.family = got.family.clone();
    assert_eq!(got, want);
    // The other branch differs.
    let b = v.courses[0].expand("B").unwrap();
    let codes: Vec<_> = b.stops.iter().map(|s| s.control.as_str()).collect();
    assert_eq!(&codes[1..4], ["31", "33", "34"]);
}

#[test]
fn loop_expansion_visits_the_centre_each_time() {
    // A bend on the leg from 44 back to the centre 42 shows that legs follow the path through the exit.
    let src = text("loop.ppen").replace(
        "</course-scribe-event>",
        "<leg id=\"1\" start-control=\"5\" end-control=\"3\"><bends><location x=\"25\" y=\"5\"/></bends></leg></course-scribe-event>",
    );
    let (_, v) = read(&src);
    let c = v.courses.into_iter().next().unwrap();
    let x = c.expand("BCA").unwrap();
    let codes: Vec<_> = x.stops.iter().map(|s| s.control.as_str()).collect();
    assert_eq!(
        codes,
        [
            "STA1", "41", "42", "44", "42", "45", "42", "43", "42", "FIN1"
        ]
    );
    assert_eq!(x.legs.len(), x.stops.len() - 1);
    let bends: Vec<_> = x.legs.iter().map(|l| l.bends.len()).collect();
    assert_eq!(bends, [0, 0, 0, 1, 0, 0, 0, 0, 0]);
    assert_eq!(x.name, "Schleife BCA");
    assert_eq!(x.family.as_deref(), Some("Schleife"));
    assert_eq!(x.length_m, None);
    assert_eq!(x.print_scale_hint, c.print_scale_hint);
}

#[test]
fn expand_rejects_unknown_codes() {
    let c = course_of("fork.ppen", "Gabel");
    assert!(matches!(
        c.expand("C"),
        Err(CodeError::Unknown { ref code, .. }) if code == "C"
    ));
}

#[test]
fn controls_lists_every_branch_control_once() {
    let fork = course_of("fork.ppen", "Gabel").controls();
    assert_eq!(fork, ["STA1", "31", "33", "32", "34", "FIN1"]);
    let lp = course_of("loop.ppen", "Schleife").controls();
    assert_eq!(lp, ["STA1", "41", "42", "43", "44", "45", "FIN1"]);
}

#[test]
fn variation_names_join_course_and_code() {
    assert_eq!(variation_name("Gabel", "AC"), "Gabel AC");
}

fn only(names: &[&str]) -> CourseFilter {
    CourseFilter::Only(names.iter().map(|n| n.to_string()).collect())
}

#[test]
fn share_specials_adds_the_variation_where_the_course_is_named() {
    let text = |courses| Special::<RawPoint>::Text {
        id: None,
        pt: RawPoint {
            x_mm: 0.0,
            y_mm: 0.0,
        },
        text: "t".into(),
        size_mm: 3.0,
        courses,
    };
    let mut specials = vec![
        text(only(&["Gabel"])),
        text(only(&["Plain"])),
        text(CourseFilter::All),
        text(only(&["Plain", "Gabel"])),
    ];
    share_specials(&mut specials, "Gabel", "Gabel A");
    share_specials(&mut specials, "Gabel", "Gabel A");
    assert_eq!(specials[0].courses(), &only(&["Gabel", "Gabel A"]));
    assert_eq!(specials[1].courses(), &only(&["Plain"]));
    assert_eq!(specials[2].courses(), &CourseFilter::All);
    assert_eq!(specials[3].courses(), &only(&["Plain", "Gabel", "Gabel A"]));
}

/// With `FREEMAPPER_COURSE_VARIATIONS_LOCAL` set to a real file, prints per course the name, the count and
/// the first three codes or the refusal. Never prints content of the file.
#[test]
fn local_real_file() {
    let Some(path) = std::env::var_os("FREEMAPPER_COURSE_VARIATIONS_LOCAL") else {
        println!("FREEMAPPER_COURSE_VARIATIONS_LOCAL is not set; skipped");
        return;
    };
    let bytes = std::fs::read(path).expect("the file named by FREEMAPPER_COURSE_VARIATIONS_LOCAL");
    let (_, v) = read_ppen_with_variations(&bytes).expect("readable .ppen");
    for (i, c) in v.courses.iter().enumerate() {
        let first: Vec<String> = c
            .codes()
            .map(|l| l.into_iter().take(3).collect())
            .unwrap_or_default();
        println!(
            "course {i}: {} variations, first codes {first:?}",
            c.count()
        );
        for code in &first {
            let x = c.expand(code).expect("a listed code expands");
            assert_eq!(x.legs.len(), x.stops.len().saturating_sub(1));
        }
    }
    for (i, r) in v.refused.iter().enumerate() {
        println!("refused {i}: {:?}", r.error);
    }
}

#[test]
fn a_loop_at_the_start_of_the_course_is_refused() {
    // The exit of the loop is the first course-control: no Purple Pen sample starts like this.
    let m = [3, 4];
    doc(vec![
        cc(3, 3, 7).lp(3, &m),
        cc(4, 3, 8).lp(3, &m),
        cc(8, 4, 3),
        cc(7, 7, 0),
    ])
    .refused(VariationError::Unverified {
        shape: Shape::LoopAtStart,
    });
    // The same loop after one plain stop is accepted.
    doc(vec![
        cc(1, 1, 3),
        cc(3, 3, 7).lp(3, &m),
        cc(4, 3, 8).lp(3, &m),
        cc(8, 4, 3),
        cc(7, 7, 0),
    ])
    .accepted();
    assert!(Shape::LoopAtStart.to_string().contains("start"));
}

#[test]
fn a_loop_of_52_bodies_is_the_most_and_53_are_refused() {
    loop_of(MAX_BRANCH_LETTERS as i64).accepted();
    loop_of(MAX_BRANCH_LETTERS as i64 + 1).refused(VariationError::TooManyBranches);
}

#[test]
fn a_refused_course_keeps_its_place_and_print_scale() {
    let d = lp3().edit(3, |mut c| {
        c.next = None;
        c
    });
    let xml = d.xml().replace(
        "<name>Gabel</name>",
        "<name>Gabel</name><options print-scale=\"7500\"/>",
    );
    let (ev, v) = read_ppen_with_variations(xml.as_bytes()).unwrap();
    assert_eq!(ev.courses.len(), 1);
    assert_eq!(v.refused.len(), 1);
    assert_eq!(v.refused[0].index, 1);
    assert_eq!(v.refused[0].print_scale_hint, Some(7500));
    // A readable course of the same file has the same fields.
    let ok = lp3().xml().replace(
        "<name>Gabel</name>",
        "<name>Gabel</name><options print-scale=\"7500\"/>",
    );
    let (_, v) = read_ppen_with_variations(ok.as_bytes()).unwrap();
    assert_eq!(
        (v.courses[0].index, v.courses[0].print_scale_hint),
        (1, Some(7500))
    );
}

#[test]
fn an_expansion_reports_the_points_it_would_cost() {
    let (_, v) = read_ppen_with_variations(&file("ppen/relay.ppen")).unwrap();
    let c = v.courses.iter().find(|c| c.name == "DoubleBranch").unwrap();
    for code in c.codes().unwrap() {
        let e = c.expand(&code).unwrap();
        let by_hand: usize = e.stops.iter().map(|s| s.circle_gaps.len()).sum::<usize>()
            + e.legs
                .iter()
                .map(|l| l.bends.len() + l.gaps.len())
                .sum::<usize>();
        assert_eq!(e.points(), by_hand, "{code}");
    }
}

#[test]
fn loop_expansion_equals_plain_course_with_its_path() {
    // `Schleife BCA` as a plain course: the same stops, each loop body followed by the centre (control 3).
    let order = [1, 2, 3, 5, 3, 6, 3, 4, 3, 7];
    let mut twin = String::from(
        "<course id=\"2\" kind=\"normal\" order=\"2\"><name>Schleife BCA</name><first course-control=\"101\"/>\
         <options print-scale=\"10000\"/></course>",
    );
    for (i, control) in order.iter().enumerate() {
        let next = if i + 1 < order.len() {
            format!("<next course-control=\"{}\"/>", 102 + i)
        } else {
            String::new()
        };
        twin.push_str(&format!(
            "<course-control id=\"{}\" control=\"{control}\">{next}</course-control>",
            101 + i
        ));
    }
    twin.push_str(
        "<leg id=\"1\" start-control=\"5\" end-control=\"3\"><bends><location x=\"25\" y=\"5\"/></bends></leg>",
    );
    let src = text("loop.ppen").replace(
        "</course-scribe-event>",
        &format!("{twin}</course-scribe-event>"),
    );
    let (ev, v) = read(&src);
    let plain = ev
        .courses
        .iter()
        .find(|c| c.name == "Schleife BCA")
        .unwrap();
    assert_eq!(plain.stops.len(), 10);
    assert_eq!(plain.legs[3].bends.len(), 1);
    let got = v.courses[0].expand("BCA").unwrap();
    let mut want = plain.clone();
    want.id = got.id;
    want.family = got.family.clone();
    assert_eq!(got, want);
}

#[test]
fn first_codes_start_the_code_list_of_fork_courses() {
    for (path, name) in [
        ("ppen/relay.ppen", "DoubleBranch"),
        ("ppen/relay.ppen", "FiveWay"),
        ("ppen/relay.ppen", "ThreeWayBranch"),
        ("fork.ppen", "Gabel"),
    ] {
        let c = course_of(path, name);
        let codes = c.codes().unwrap();
        let n = codes.len().min(10);
        assert_eq!(c.first_codes(10), codes[..n], "{name}");
    }
}

#[test]
fn the_graph_of_a_variation_course_can_be_read() {
    use freemapper_course::variation::SplitKind;
    // `relay.ppen` `TwoWayBranch`: a fork of two branches somewhere on the trunk.
    let c = course_of("ppen/relay.ppen", "TwoWayBranch");
    let (nodes, splits) = (c.nodes(), c.splits());
    assert_eq!(splits.len(), 1);
    assert_eq!(splits[0].kind, SplitKind::Fork);
    assert_eq!(splits[0].members.len(), 2);
    // Every member belongs to the group, and the join is a node of the course.
    for m in &splits[0].members {
        assert_eq!(nodes[*m].split, Some(0));
    }
    assert!(splits[0].end < nodes.len());
    // Node 0 is the first course-control and carries its control code.
    assert!(!nodes[0].stop.control.is_empty());
}
