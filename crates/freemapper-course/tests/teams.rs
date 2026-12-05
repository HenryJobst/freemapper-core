// SPDX-License-Identifier: AGPL-3.0-or-later

//! The team table of an IOF XML 3.0 export (Purple Pen's relay assignment).

use freemapper_course::model::MAX_NAME_LEN;
use freemapper_course::variation::VariationCourse;
use freemapper_course::{
    CourseError, MAX_TEAM_LEGS, read_ppen_with_variations, read_team_assignments,
};

fn file(path: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/courses/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

const NS: &str = "http://www.orienteering.org/datastandard/3.0";

fn table(rows: &str) -> String {
    format!("<CourseData xmlns=\"{NS}\"><RaceCourseData>{rows}</RaceCourseData></CourseData>")
}

fn team(bib: &str, members: &[(&str, &str, &str)]) -> String {
    let mut s = format!("<TeamCourseAssignment><BibNumber>{bib}</BibNumber>");
    for (leg, course, family) in members {
        s.push_str(&format!(
            "<TeamMemberCourseAssignment><Leg>{leg}</Leg><CourseName>{course}</CourseName>\
             <CourseFamily>{family}</CourseFamily></TeamMemberCourseAssignment>"
        ));
    }
    s.push_str("</TeamCourseAssignment>");
    s
}

#[test]
fn reads_purple_pen_team_table() {
    // doublebranch_baseline.xml: 143 teams of 6 legs. Line 12 is the first course name (team 1, leg 1,
    // `DoubleBranch AE`); line 4865 is the last (team 143, leg 6, `DoubleBranch AE`).
    let t = read_team_assignments(&file("ppen/relay/doublebranch_baseline.xml")).unwrap();
    assert_eq!(t.legs.len(), 858);
    let first = &t.legs[0];
    assert_eq!(first.team.as_deref(), Some("1"));
    assert_eq!(first.leg, Some(1));
    assert_eq!(first.course, "DoubleBranch AE");
    assert_eq!(first.family.as_deref(), Some("DoubleBranch"));
    let last = t.legs.last().unwrap();
    assert_eq!(last.team.as_deref(), Some("143"));
    assert_eq!(last.leg, Some(6));
    assert_eq!(last.course, "DoubleBranch AE");
    for l in &t.legs {
        let family = l.family.as_deref().unwrap();
        assert!(l.course.starts_with(&format!("{family} ")), "{l:?}");
    }
    let codes = t.codes_by_family();
    // Row order of the first team (legs 1 to 6), not sorted.
    assert_eq!(
        codes,
        [(
            "DoubleBranch".to_string(),
            ["AE", "BD", "AC", "BE", "AD", "BC"]
                .map(String::from)
                .to_vec()
        )]
    );
}

#[test]
fn team_codes_exist_in_their_course() {
    let (_, v) = read_ppen_with_variations(&file("ppen/relay.ppen")).unwrap();
    let t = read_team_assignments(&file("ppen/relay/doublebranch_baseline.xml")).unwrap();
    for (family, codes) in t.codes_by_family() {
        let c: &VariationCourse = v.courses.iter().find(|c| c.name == family).unwrap();
        for code in codes {
            assert!(c.variation_path(&code).is_ok(), "{family} {code}");
        }
    }
}

#[test]
fn rows_without_course_name_are_skipped() {
    let xml = table(
        "<TeamCourseAssignment><BibNumber>7</BibNumber>\
         <TeamMemberCourseAssignment><Leg>1</Leg><CourseFamily>F</CourseFamily></TeamMemberCourseAssignment>\
         <TeamMemberCourseAssignment><Leg>2</Leg><CourseName>F A</CourseName></TeamMemberCourseAssignment>\
         <TeamMemberCourseAssignment><Leg>3</Leg><CourseName>  </CourseName></TeamMemberCourseAssignment>\
         </TeamCourseAssignment>",
    );
    let t = read_team_assignments(xml.as_bytes()).unwrap();
    assert_eq!(t.legs.len(), 1);
    assert_eq!(t.legs[0].course, "F A");
    assert_eq!(t.legs[0].family, None);
    assert_eq!(t.legs[0].team.as_deref(), Some("7"));
    assert_eq!(t.legs[0].leg, Some(2));
    // Without a family the course name gives no code, and the row stays in `legs` for the caller to match by
    // its whole name.
    assert!(t.codes_by_family().is_empty());
    assert_eq!(t.legs[0].course, "F A");
}

#[test]
fn namespaced_and_plain_elements_read_alike() {
    let rows = team("1", &[("1", "F A", "F"), ("2", "F B", "F")]);
    let plain = format!("<CourseData><RaceCourseData>{rows}</RaceCourseData></CourseData>");
    let prefixed = format!(
        "<iof:CourseData xmlns:iof=\"{NS}\"><iof:RaceCourseData>{}</iof:RaceCourseData></iof:CourseData>",
        rows.replace("<", "<iof:").replace("<iof:/", "</iof:")
    );
    let a = read_team_assignments(plain.as_bytes()).unwrap();
    let b = read_team_assignments(table(&rows).as_bytes()).unwrap();
    let c = read_team_assignments(prefixed.as_bytes()).unwrap();
    assert_eq!(a.legs.len(), 2);
    assert_eq!(a, b);
    assert_eq!(a, c);
}

#[test]
fn not_course_data_is_refused() {
    let e = read_team_assignments(b"<ResultList><RaceCourseData/></ResultList>").unwrap_err();
    assert!(
        matches!(&e, CourseError::Unsupported(m) if m == "not an IOF XML 3.0 CourseData file"),
        "{e:?}"
    );
}

#[test]
fn too_many_legs_is_a_limit_error() {
    let member =
        "<TeamMemberCourseAssignment><CourseName>F A</CourseName></TeamMemberCourseAssignment>";
    let one = format!(
        "<TeamCourseAssignment>{}</TeamCourseAssignment>",
        member.repeat(1000)
    );
    let ok = table(&one.repeat(MAX_TEAM_LEGS / 1000));
    assert_eq!(
        read_team_assignments(ok.as_bytes()).unwrap().legs.len(),
        MAX_TEAM_LEGS
    );
    let over = table(&format!("{}{one}", one.repeat(MAX_TEAM_LEGS / 1000)));
    let e = read_team_assignments(over.as_bytes()).unwrap_err();
    assert!(matches!(e, CourseError::Limit(_)), "{e:?}");
}

#[test]
fn no_teams_is_an_empty_result_and_unknown_elements_are_ignored() {
    let t = read_team_assignments(table("").as_bytes()).unwrap();
    assert!(t.legs.is_empty() && t.codes_by_family().is_empty());
    let t = read_team_assignments(b"<CourseData/>").unwrap();
    assert!(t.legs.is_empty());
    let xml = table(&format!(
        "<Surprise><Leg>9</Leg></Surprise>{}",
        team("1", &[("1", "F A", "F")]).replace(
            "<Leg>",
            "<Extra>x<Deep><CourseName>NO</CourseName></Deep></Extra><Leg>"
        )
    ));
    let t = read_team_assignments(xml.as_bytes()).unwrap();
    assert_eq!(t.legs.len(), 1);
    assert_eq!(t.legs[0].course, "F A");
}

#[test]
fn team_falls_back_to_name_and_odd_characters_survive() {
    let xml = table(
        "<TeamCourseAssignment><TeamName>Team &amp; Co &#228;</TeamName>\
         <TeamMemberCourseAssignment><Leg>x</Leg><CourseName>Wald &lt;1&gt; AB</CourseName>\
         <CourseFamily>Wald &lt;1&gt;</CourseFamily></TeamMemberCourseAssignment></TeamCourseAssignment>\
         <TeamCourseAssignment><TeamMemberCourseAssignment><CourseName><![CDATA[Ü ¶ 日本 C]]></CourseName>\
         </TeamMemberCourseAssignment></TeamCourseAssignment>",
    );
    let t = read_team_assignments(xml.as_bytes()).unwrap();
    assert_eq!(t.legs[0].team.as_deref(), Some("Team & Co ä"));
    assert_eq!(t.legs[0].leg, None);
    assert_eq!(t.legs[0].course, "Wald <1> AB");
    assert_eq!(t.legs[1].team, None);
    assert_eq!(t.legs[1].course, "Ü ¶ 日本 C");
    assert_eq!(
        t.codes_by_family(),
        [("Wald <1>".to_string(), vec!["AB".to_string()])]
    );
}

#[test]
fn hostile_input_is_refused_without_a_panic() {
    let long = "x".repeat(MAX_NAME_LEN + 1);
    let e = read_team_assignments(table(&team("1", &[("1", &long, "F")])).as_bytes()).unwrap_err();
    assert!(matches!(e, CourseError::Limit(_)), "{e:?}");
    let deep = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
    let e =
        read_team_assignments(format!("<CourseData>{deep}</CourseData>").as_bytes()).unwrap_err();
    assert!(matches!(e, CourseError::Limit(_)), "{e:?}");
    let doctype = "<!DOCTYPE CourseData [<!ENTITY x \"y\">]><CourseData/>";
    assert!(read_team_assignments(doctype.as_bytes()).is_err());
    let entity = table("<TeamCourseAssignment>&x;</TeamCourseAssignment>");
    assert!(read_team_assignments(entity.as_bytes()).is_err());
    assert!(read_team_assignments(b"").is_err());
    assert!(read_team_assignments(b"<CourseData><RaceCourseData>").is_err());
    assert!(read_team_assignments(&[0xff, 0xfe, b'<']).is_err());
    let big = vec![b' '; 51 * 1024 * 1024];
    assert!(matches!(
        read_team_assignments(&big),
        Err(CourseError::Limit(_))
    ));
}

#[test]
fn reads_the_small_hand_made_table() {
    let t = read_team_assignments(&file("ppen/relay/small-teams.xml")).unwrap();
    let rows: Vec<_> = t
        .legs
        .iter()
        .map(|l| {
            (
                l.team.as_deref().unwrap(),
                l.leg.unwrap(),
                l.course.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("1", 1, "Wald 1 AC"),
            ("1", 2, "Sprint BD"),
            ("Beta", 1, "Wald 1 AD"),
            ("Beta", 2, "Wald 1 AC"),
        ]
    );
    let codes = t.codes_by_family();
    // Families and codes in the order of their first row, each code once.
    assert_eq!(
        codes,
        [
            (
                "Wald 1".to_string(),
                vec!["AC".to_string(), "AD".to_string()]
            ),
            ("Sprint".to_string(), vec!["BD".to_string()]),
        ]
    );
}
