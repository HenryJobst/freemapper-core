// SPDX-License-Identifier: AGPL-3.0-or-later

//! Reader for the team table of an IOF XML 3.0 `CourseData` file: Purple Pen's relay assignment, one
//! `TeamCourseAssignment` per team with a `TeamMemberCourseAssignment` per leg.
//!
//! Each leg names its course as `<course family> <variation code>` (`CourseName`, for example
//! `DoubleBranch AE`) and the family in `CourseFamily`. The reader keeps the whole name and the family and
//! leaves the splitting to [`TeamAssignments::codes_by_family`]. It shares the guards of the course readers:
//! the size limit, no DOCTYPE or foreign entities (ADR 0019), a depth limit and bounded names. Everything else
//! in the file is ignored, so a file without a team table gives an empty result.

use quick_xml::events::BytesStart;

use super::CourseError;
use super::model::{MAX_NAME_LEN, MAX_XML_DEPTH};
use super::xml::{Handler, TextBudget, bounded, drive, local};

/// Most rows (one per team member) one read returns.
pub const MAX_TEAM_LEGS: usize = 100_000;

/// The legs of a team table, in file order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TeamAssignments {
    /// One row per `TeamMemberCourseAssignment` that names a course, in file order. The rows are public: a
    /// leg without a `CourseFamily` is matched by its whole `course` name.
    pub legs: Vec<TeamLeg>,
}

/// One leg of one team.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamLeg {
    /// `BibNumber` of the team, else its `TeamName`.
    pub team: Option<String>,
    /// The `Leg` number; `None` when missing or not a number.
    pub leg: Option<u32>,
    /// The `CourseName`, whole, such as `DoubleBranch AE`.
    pub course: String,
    /// The `CourseFamily`, the name of the course the variation belongs to.
    pub family: Option<String>,
}

impl TeamAssignments {
    /// Per course family, the distinct variation codes assigned, families and codes in the order of their
    /// first row: the course name after `<family> `. A leg without a family, or whose name does not start
    /// with the family and a space, adds no code here; it stays in [`Self::legs`], and a caller that wants
    /// those rows matches `course` against `<course> <code>` itself.
    pub fn codes_by_family(&self) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for l in &self.legs {
            let Some(family) = l.family.as_deref() else {
                continue;
            };
            let code = l
                .course
                .strip_prefix(family)
                .and_then(|r| r.strip_prefix(' '))
                .map(str::trim)
                .filter(|c| !c.is_empty());
            let Some(code) = code else { continue };
            let at = match out.iter().position(|(f, _)| f == family) {
                Some(at) => at,
                None => {
                    out.push((family.to_string(), Vec::new()));
                    out.len() - 1
                }
            };
            let codes = &mut out[at].1;
            if !codes.iter().any(|c| c == code) {
                codes.push(code.to_string());
            }
        }
        out
    }
}

/// Parses the team table of an IOF XML 3.0 `CourseData` file.
pub fn read_team_assignments(bytes: &[u8]) -> Result<TeamAssignments, CourseError> {
    let mut state = State::default();
    drive(bytes, &mut state)?;
    if !state.seen_root || !state.stack.is_empty() {
        return Err(CourseError::Xml("the document is incomplete".into()));
    }
    Ok(TeamAssignments { legs: state.legs })
}

#[derive(Default)]
struct State {
    stack: Vec<String>,
    seen_root: bool,
    text: String,
    budget: TextBudget,
    legs: Vec<TeamLeg>,
    /// Index in `legs` where the open team's rows start.
    team_start: usize,
    bib: Option<String>,
    team_name: Option<String>,
    /// The open member's fields.
    leg: Option<u32>,
    course: Option<String>,
    family: Option<String>,
}

impl State {
    /// The path below the root is exactly `path`.
    fn at(&self, path: &[&str]) -> bool {
        self.stack.len() == path.len() + 1
            && self.stack[1..]
                .iter()
                .map(String::as_str)
                .eq(path.iter().copied())
    }

    fn value(&mut self, what: &str) -> Result<Option<String>, CourseError> {
        let t = self.text.trim();
        if t.is_empty() {
            return Ok(None);
        }
        let t = bounded(t, MAX_NAME_LEN, what)?;
        self.budget.copy(&t).map(Some)
    }
}

const TEAM: [&str; 2] = ["RaceCourseData", "TeamCourseAssignment"];
const MEMBER: [&str; 3] = [TEAM[0], TEAM[1], "TeamMemberCourseAssignment"];

impl Handler for State {
    fn begin(&mut self, e: &BytesStart<'_>) -> Result<(), CourseError> {
        let name = local(e);
        if self.stack.len() >= MAX_XML_DEPTH {
            return Err(CourseError::Limit(format!(
                "nesting too deep: more than {MAX_XML_DEPTH} levels of elements"
            )));
        }
        if self.stack.is_empty() {
            if self.seen_root || name != "CourseData" {
                return Err(CourseError::Unsupported(
                    "not an IOF XML 3.0 CourseData file".into(),
                ));
            }
            self.seen_root = true;
        } else if self.at(&TEAM[..1]) && name == TEAM[1] {
            self.team_start = self.legs.len();
            self.bib = None;
            self.team_name = None;
        } else if self.at(&TEAM) && name == MEMBER[2] {
            self.leg = None;
            self.course = None;
            self.family = None;
        }
        self.stack.push(name);
        self.text.clear();
        Ok(())
    }

    fn end(&mut self) -> Result<(), CourseError> {
        let Some(name) = self.stack.pop().map(|n| (n, self.stack.len())) else {
            return Ok(());
        };
        match name.0.as_str() {
            "BibNumber" if self.at(&TEAM) => self.bib = self.value("a team number")?,
            "TeamName" if self.at(&TEAM) => self.team_name = self.value("a team name")?,
            "Leg" if self.at(&MEMBER) => {
                self.leg = self.text.trim().parse().ok();
            }
            "CourseName" if self.at(&MEMBER) => self.course = self.value("a course name")?,
            "CourseFamily" if self.at(&MEMBER) => self.family = self.value("a course family")?,
            "TeamMemberCourseAssignment" if self.at(&TEAM) => {
                if let Some(course) = self.course.take() {
                    if self.legs.len() >= MAX_TEAM_LEGS {
                        return Err(CourseError::Limit(format!(
                            "more than {MAX_TEAM_LEGS} team legs"
                        )));
                    }
                    self.legs.push(TeamLeg {
                        team: None,
                        leg: self.leg,
                        course,
                        family: self.family.take(),
                    });
                }
            }
            "TeamCourseAssignment" if self.at(&TEAM[..1]) => {
                let team = self.bib.take().or_else(|| self.team_name.take());
                for l in &mut self.legs[self.team_start..] {
                    l.team = team.clone();
                }
            }
            _ => {}
        }
        self.text.clear();
        Ok(())
    }

    fn text(&mut self, s: &str) {
        // Only the short values are read; a long run of text in anything else is not collected.
        if self.text.len() <= 4 * MAX_NAME_LEN {
            self.text.push_str(s);
        }
    }
}
