// SPDX-License-Identifier: AGPL-3.0-or-later

use super::super::SpecialLooks;
use freemapper_course::extras::MapIssueAt;
use freemapper_course::{ControlKind, CourseFilter, CourseKind, FittedEvent, Special};
use freemapper_omap::MapCoord;

use super::super::tests::{control, course, event, sizes};
use super::super::{
    MAP_ISSUE_LENGTH_MM, MAP_ISSUE_WIDTH_MM, Overprint, ScoreLabelStyle, number_size,
    number_size_styled, overprint, overprint_with_course_look, stop_symbols,
    stop_symbols_with_look,
};
use super::CourseLook;
use crate::page::{DirectColour, Pt, Shape, SheetItem};

fn page(c: MapCoord) -> Pt {
    (f64::from(c.x) / 1000.0, f64::from(c.y) / 1000.0)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Start, control 31, a map exchange at control 32, a finish, and a forbidden route of 30 mm.
fn sheet() -> FittedEvent {
    event(
        vec![
            control("S1", ControlKind::Start, Some((0, 0))),
            control("31", ControlKind::Control, Some((50, 0))),
            control("32", ControlKind::Control, Some((50, 50))),
            control("F1", ControlKind::Finish, Some((0, 50))),
        ],
        vec![Special::ForbiddenRoute {
            id: None,
            path: vec![MapCoord::new(0, 90_000), MapCoord::new(30_000, 90_000)],
            courses: CourseFilter::All,
        }],
    )
}

fn drawn(look: &CourseLook, factor: f64) -> Overprint {
    let mut c = course(CourseKind::Normal, &["S1", "31", "32", "F1"]);
    c.stops[2].kind = Some(ControlKind::MapExchange);
    let numbers = [
        ("31".to_string(), (60.0, 0.0)),
        ("32".to_string(), (60.0, 50.0)),
    ];
    overprint_with_course_look(
        &c,
        &sheet(),
        &numbers,
        page,
        &sizes(),
        factor,
        ScoreLabelStyle::Code,
        None,
        look,
    )
}

fn fills(shapes: &[Shape]) -> Vec<&Vec<Pt>> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Fill { rings, .. } => Some(&rings[0]),
            _ => None,
        })
        .collect()
}

/// Smallest and largest x of a ring, and its middle y.
fn extent(ring: &[Pt]) -> (f64, f64, f64) {
    let range = |v: fn(&Pt) -> f64| {
        ring.iter()
            .map(v)
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
    };
    let (x, y) = (range(|p| p.0), range(|p| p.1));
    (x.0, x.1, (y.0 + y.1) / 2.0)
}

#[test]
fn the_default_look_draws_as_before() {
    let mut c = course(CourseKind::Normal, &["S1", "31", "32", "F1"]);
    c.stops[2].kind = Some(ControlKind::MapExchange);
    let numbers = [
        ("31".to_string(), (60.0, 0.0)),
        ("32".to_string(), (60.0, 50.0)),
    ];
    let plain = overprint(&c, &sheet(), &numbers, page, &sizes(), 1.5);
    assert_eq!(drawn(&CourseLook::default(), 1.5), plain);
}

#[test]
fn a_centre_dot_lies_in_every_control_circle_and_grows_with_the_course_factor() {
    let look = CourseLook {
        center_dot_mm: 0.5,
        ..CourseLook::default()
    };
    let o = drawn(&look, 1.5);
    let dots: Vec<_> = fills(&o.upper).into_iter().map(|r| extent(r)).collect();
    // Control 31 and the map exchange at control 32; none at start and finish.
    assert_eq!(dots.len(), 2, "{dots:?}");
    for ((left, right, y), centre_y) in dots.into_iter().zip([0.0, 50.0]) {
        assert!(near(left, 50.0 - 0.375) && near(right, 50.0 + 0.375) && near(y, centre_y));
    }
    assert!(fills(&o.lower).is_empty());
}

#[test]
fn bold_numbers_use_the_bold_face_and_its_width() {
    let look = CourseLook {
        number_bold: true,
        ..CourseLook::default()
    };
    let o = drawn(&look, 1.0);
    let bold: Vec<bool> = o
        .upper
        .iter()
        .filter_map(|s| match s {
            Shape::Text { bold, .. } => Some(*bold),
            _ => None,
        })
        .collect();
    assert_eq!(bold, [true, true]);
    let (w, h) = number_size_styled("Mix", 4.0, &look, 1.0);
    assert!(w > number_size("Mix", 4.0).0);
    assert!(near(h, 4.0));
}

#[test]
fn an_outline_is_white_under_the_number_and_twice_its_width_as_a_stroke() {
    let look = CourseLook {
        number_outline_mm: 0.3,
        ..CourseLook::default()
    };
    let o = drawn(&look, 1.5);
    let white: Vec<(Pt, Option<f64>)> = o
        .own
        .iter()
        .map(|item| match item {
            SheetItem::Shape {
                colour,
                shape: Shape::Text { origin, stroke, .. },
            } => {
                assert_eq!(*colour, DirectColour::WHITE);
                (*origin, *stroke)
            }
            other => panic!("{other:?}"),
        })
        .collect();
    let purple: Vec<Pt> = o
        .upper
        .iter()
        .filter_map(|s| match s {
            Shape::Text { origin, .. } => Some(*origin),
            _ => None,
        })
        .collect();
    // Per number the outline and the white inside of the digits, at the place of the purple number.
    assert_eq!(white.len(), 4);
    for (pair, at) in white.chunks(2).zip(&purple) {
        assert!(pair[0].1.is_some_and(|w| near(w, 0.9)) && pair[1].1.is_none());
        assert!(pair.iter().all(|(origin, _)| origin == at));
    }
}

#[test]
fn an_outline_widens_the_box_of_a_number_on_every_side() {
    let look = CourseLook {
        number_outline_mm: 0.3,
        ..CourseLook::default()
    };
    let (w, h) = number_size("12", 6.0);
    let (wide, high) = number_size_styled("12", 6.0, &look, 1.5);
    assert!(near(wide - w, 0.9) && near(high - h, 0.9));
    assert_eq!(
        number_size_styled("12", 6.0, &CourseLook::default(), 1.5),
        (w, h)
    );
}

#[test]
fn the_circle_ratio_grows_the_crosses_of_a_forbidden_route_but_not_their_number() {
    let crosses = |ratio: f64| -> Vec<(f64, f64)> {
        let look = CourseLook {
            circle_ratio: ratio,
            ..CourseLook::default()
        };
        drawn(&look, 1.0)
            .upper
            .iter()
            .filter_map(|s| match s {
                Shape::Stroke { path, width, .. } if path.len() == 2 && path[0].1 > 80.0 => {
                    Some(((path[0].0 - path[1].0).hypot(path[0].1 - path[1].1), *width))
                }
                _ => None,
            })
            .collect()
    };
    let (plain, large) = (crosses(1.0), crosses(1.5));
    assert_eq!((plain.len(), large.len()), (12, 12));
    assert!(plain.iter().all(|(l, w)| near(*l, 3.0) && near(*w, 0.35)));
    assert!(large.iter().all(|(l, w)| near(*l, 4.5) && near(*w, 0.525)));
}

#[test]
fn the_circle_ratio_grows_the_bar_of_a_map_issue_point_and_its_obstacle() {
    let mut start = control("S1", ControlKind::Start, Some((0, 0)));
    start.map_issue = Some(MapIssueAt::Beginning);
    let e = event(
        vec![start, control("31", ControlKind::Control, Some((50, 0)))],
        Vec::new(),
    );
    let c = course(CourseKind::Normal, &["S1", "31"]);
    let look = CourseLook {
        circle_ratio: 2.0,
        ..CourseLook::default()
    };
    let o = overprint_with_course_look(
        &c,
        &e,
        &[],
        page,
        &sizes(),
        1.0,
        ScoreLabelStyle::Code,
        None,
        &look,
    );
    let Shape::Stroke { path, width, .. } = &o.upper[0] else {
        panic!("a bar");
    };
    let length = (path[0].0 - path[1].0).hypot(path[0].1 - path[1].1);
    assert!(near(length, 2.0 * MAP_ISSUE_LENGTH_MM) && near(*width, 2.0 * MAP_ISSUE_WIDTH_MM));
    let plain = stop_symbols(&c, &e, page, &sizes(), 1.0)[0].2;
    let large = stop_symbols_with_look(&c, &e, page, &sizes(), 1.0, &look)[0].2;
    assert!(near(large, 2.0 * plain));
}

/// Purple Pen keeps the crosses of a forbidden route as they are when the course lines get wider.
#[test]
fn wider_course_lines_leave_the_crosses_of_a_forbidden_route_alone() {
    let mut wide = sizes();
    wide.line_width_mm *= 4.0;
    let c = course(CourseKind::Normal, &["S1", "31"]);
    let o = overprint_with_course_look(
        &c,
        &sheet(),
        &[],
        page,
        &wide,
        1.0,
        ScoreLabelStyle::Code,
        None,
        &CourseLook::default(),
    );
    let widths: Vec<f64> = o
        .upper
        .iter()
        .filter_map(|s| match s {
            Shape::Stroke { path, width, .. } if path.len() == 2 && path[0].1 > 80.0 => {
                Some(*width)
            }
            _ => None,
        })
        .collect();
    assert_eq!(widths.len(), 12);
    assert!(widths.iter().all(|w| near(*w, 0.35)), "{widths:?}");
}

#[test]
fn a_registration_mark_takes_both_ratios() {
    let mut e = sheet();
    e.specials = vec![Special::RegistrationMark {
        id: None,
        pt: MapCoord::new(10_000, 90_000),
        courses: CourseFilter::All,
    }];
    let c = course(CourseKind::Normal, &["S1", "31"]);
    let styles = Default::default();
    let images = Default::default();
    let looks = SpecialLooks {
        styles: &styles,
        images: &images,
    };
    let look = CourseLook {
        circle_ratio: 1.5,
        line_ratio: 2.0,
        ..CourseLook::default()
    };
    let o = overprint_with_course_look(
        &c,
        &e,
        &[],
        page,
        &sizes(),
        1.0,
        ScoreLabelStyle::Code,
        Some(looks),
        &look,
    );
    let arms: Vec<(f64, f64)> = o
        .upper
        .iter()
        .filter_map(|s| match s {
            Shape::Stroke { path, width, .. } if path[0].1 > 80.0 => {
                Some(((path[0].0 - path[1].0).hypot(path[0].1 - path[1].1), *width))
            }
            _ => None,
        })
        .collect();
    assert_eq!(arms.len(), 2);
    assert!(
        arms.iter().all(|(l, w)| near(*l, 6.0) && near(*w, 0.2)),
        "{arms:?}"
    );
}
