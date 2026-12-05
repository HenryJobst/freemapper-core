// SPDX-License-Identifier: AGPL-3.0-or-later

//! The fork and loop graph of Purple Pen courses (ADR 0048).

use freemapper_course::model::{CourseNote, MAX_STOPS_PER_COURSE};
use freemapper_course::variation::{
    MAX_BRANCH_LETTERS, MAX_SPLIT_DEPTH, VariationCourse, VariationError, Variations,
};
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
fn nesting_is_read_to_the_depth_limit_and_refused_beyond() {
    let at_limit = nested(MAX_SPLIT_DEPTH as i64).accepted();
    assert_eq!(at_limit.index, 1);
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
    // A loop in a loop body and a fork in a loop body.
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
