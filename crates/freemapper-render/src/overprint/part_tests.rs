// SPDX-License-Identifier: AGPL-3.0-or-later

//! The overprint of course parts, cut by `freemapper_course::course_parts`.

use std::collections::{BTreeMap, BTreeSet};

use super::tests::{control, course, event, sizes};
use super::*;
use crate::page::{Cap, Join};
use freemapper_course::{SpecialStyles, course_parts};

/// Page mm are map mm.
fn page(c: MapCoord) -> Pt {
    (f64::from(c.x) / 1000.0, f64::from(c.y) / 1000.0)
}

/// Controls 31, 32 and 33, a map exchange point X1 between start and finish, all far apart.
fn an_event() -> FittedEvent {
    event(
        vec![
            control("S1", ControlKind::Start, Some((0, 0))),
            control("31", ControlKind::Control, Some((50, 0))),
            control("32", ControlKind::Control, Some((50, 50))),
            control("X1", ControlKind::MapExchange, Some((25, 80))),
            control("33", ControlKind::Control, Some((0, 50))),
            control("F1", ControlKind::Finish, Some((-50, 50))),
        ],
        Vec::new(),
    )
}

/// S1, 31, 32 with a map exchange, 33, F1.
fn exchange_at_a_control() -> Course<MapCoord> {
    let mut c = course(CourseKind::Normal, &["S1", "31", "32", "33", "F1"]);
    c.stops[2].kind = Some(ControlKind::MapExchange);
    c
}

/// S1, 31, the exchange point X1 with a marked route to it, 33, F1.
fn exchange_at_a_point() -> Course<MapCoord> {
    let mut c = course(CourseKind::Normal, &["S1", "31", "X1", "33", "F1"]);
    c.legs[1].marked_route = true;
    c
}

/// The two parts of `c`, cut in `e`; the first shows the finish when `show_finish` says so.
fn halves(c: &Course<MapCoord>, e: &FittedEvent, show_finish: bool) -> [Course<MapCoord>; 2] {
    let show: BTreeSet<u32> = show_finish.then_some(1).into_iter().collect();
    course_parts(c, &e.controls, &show).try_into().unwrap()
}

fn draw(c: &Course<MapCoord>, e: &FittedEvent) -> Overprint {
    overprint(c, e, &[], page, &sizes(), 1.0)
}

/// Centres and radii of the closed circles of `shapes`; a closed path of three points is a triangle.
fn circles(shapes: &[Shape]) -> Vec<(i32, i32, i32)> {
    closed(shapes)
        .filter(|p| p.len() > 3)
        .map(|p| {
            let (cx, cy, x) = extent(p);
            (
                cx.round() as i32,
                cy.round() as i32,
                (x - cx).round() as i32,
            )
        })
        .collect()
}

/// Centres of the triangles of `shapes`, in whole mm.
fn triangles(shapes: &[Shape]) -> Vec<(i32, i32)> {
    closed(shapes)
        .filter(|p| p.len() == 3)
        .map(|p| {
            let mean = |f: fn(&Pt) -> f64| (p.iter().map(f).sum::<f64>() / 3.0).round() as i32;
            (mean(|p| p.0), mean(|p| p.1))
        })
        .collect()
}

fn closed(shapes: &[Shape]) -> impl Iterator<Item = &[Pt]> {
    shapes.iter().filter_map(|s| match s {
        Shape::Stroke {
            path, closed: true, ..
        } => Some(path.as_slice()),
        _ => None,
    })
}

/// The centre of the box around `path` and its right edge.
fn extent(path: &[Pt]) -> (f64, f64, f64) {
    let fold = |f: fn(&Pt) -> f64| {
        path.iter()
            .map(f)
            .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let ((x0, x1), (y0, y1)) = (fold(|p| p.0), fold(|p| p.1));
    ((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1)
}

fn near(a: Pt, b: Pt) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) < 1e-6
}

#[test]
fn a_part_that_ends_at_a_control_has_no_triangle() {
    let e = an_event();
    let [first, second] = halves(&exchange_at_a_control(), &e, false);
    let o = draw(&first, &e);
    assert_eq!(circles(&o.lower), [(50, 0, 3), (50, 50, 3)]);
    assert_eq!(triangles(&o.lower), [(0, 0)], "the start");
    assert!(o.upper.is_empty(), "{:?}", o.upper);
    let o = draw(&second, &e);
    assert_eq!(
        circles(&o.lower),
        [(50, 50, 3), (0, 50, 3), (-50, 50, 2), (-50, 50, 3)]
    );
    assert_eq!(triangles(&o.upper), [(50, 50)]);
}

#[test]
fn an_exchange_point_at_the_end_is_not_drawn_but_its_route_is() {
    let e = an_event();
    let [first, second] = halves(&exchange_at_a_point(), &e, false);
    let o = draw(&first, &e);
    assert_eq!(circles(&o.lower), [(50, 0, 3)]);
    assert!(triangles(&o.upper).is_empty());
    assert!(!o.upper.is_empty(), "the dashes of the marked route");
    // The route runs to the point itself: Purple Pen gives a hidden control the leg radius 0.
    let end = |lines: Vec<(usize, Vec<Pt>)>| *lines.last().unwrap().1.last().unwrap();
    assert!(near(
        end(leg_lines(&first, &e, page, &sizes(), 1.0)),
        (25.0, 80.0)
    ));
    assert!(near(
        end(flagged_lines(&first, &e, page, &sizes(), 1.0)),
        (25.0, 80.0)
    ));
    // Nothing stands there for a number to avoid.
    let stops: Vec<usize> = stop_symbols(&first, &e, page, &sizes(), 1.0)
        .iter()
        .map(|s| s.0)
        .collect();
    assert_eq!(stops, [0, 1]);
    // The next part starts with the triangle.
    assert_eq!(triangles(&draw(&second, &e).upper), [(25, 80)]);
}

#[test]
fn the_finish_of_show_finish_has_no_leg_and_no_number() {
    let e = an_event();
    let c = exchange_at_a_control();
    let [plain, second] = halves(&c, &e, false);
    let [first, second_too] = halves(&c, &e, true);
    let (without, with) = (draw(&plain, &e), draw(&first, &e));
    // The two finish circles come on top of what the part draws anyway, and nothing else does.
    let more = with.lower.len() - without.lower.len();
    assert_eq!(more, 2);
    assert_eq!(with.lower[..without.lower.len()], without.lower[..]);
    assert_eq!(
        circles(&with.lower[without.lower.len()..]),
        [(-50, 50, 2), (-50, 50, 3)]
    );
    assert_eq!(with.upper, without.upper);
    let legs = |c: &Course<MapCoord>| leg_lines(c, &e, page, &sizes(), 1.0);
    assert_eq!(legs(&first), legs(&plain));
    assert_eq!(labels(&first, &e).len(), 2);
    // Numbers keep away from it: it follows the stops as one more symbol.
    let symbols = stop_symbols(&first, &e, page, &sizes(), 1.0);
    assert_eq!(symbols.len(), 4);
    assert_eq!(symbols[3], (3, (-50.0, 50.0), 3.25));
    // The last part has its finish as a stop, once.
    assert_eq!(draw(&second, &e), draw(&second_too, &e));
}

#[test]
fn the_shown_finish_keeps_the_gaps_of_its_circles() {
    let e = an_event();
    let mut c = exchange_at_a_control();
    c.stops[4].circle_gaps = vec![(-30.0, 30.0)];
    let [plain, _] = halves(&c, &e, false);
    let [first, _] = halves(&c, &e, true);
    let o = draw(&first, &e);
    assert_eq!(o.lower.len(), draw(&plain, &e).lower.len() + 2);
    // Both finish circles are open arcs now.
    assert_eq!(circles(&o.lower), [(50, 0, 3), (50, 50, 3)]);
}

#[test]
fn numbers_run_on_across_the_cut() {
    let e = an_event();
    let [first, second] = halves(&exchange_at_a_control(), &e, false);
    let texts = |c: &Course<MapCoord>| -> Vec<(String, String)> {
        labels(c, &e)
            .into_iter()
            .map(|(_, control, text)| (control.code.clone(), text))
            .collect()
    };
    let pair = |code: &str, text: &str| (code.to_string(), text.to_string());
    assert_eq!(texts(&first), [pair("31", "1"), pair("32", "2")]);
    assert_eq!(texts(&second), [pair("32", "2"), pair("33", "3")]);
}

#[test]
fn special_objects_follow_the_filter_name() {
    let mut e = an_event();
    let [first, _] = halves(&exchange_at_a_control(), &e, false);
    let line_for = |name: &str| Special::Line {
        id: None,
        path: vec![MapCoord::new(0, 0), MapCoord::new(9_000, 0)],
        courses: CourseFilter::Only(vec![name.to_string()]),
    };
    let (styles, images) = (SpecialStyles::default(), BTreeMap::new());
    let mut shapes = |special: Option<Special<MapCoord>>, looks: bool| {
        e.specials = special.into_iter().collect();
        let o = overprint_with_looks(
            &first,
            &e,
            &[],
            page,
            &sizes(),
            1.0,
            ScoreLabelStyle::Code,
            looks.then_some(SpecialLooks {
                styles: &styles,
                images: &images,
            }),
        );
        o.lower.len() + o.upper.len() + o.own.len()
    };
    for looks in [false, true] {
        let none = shapes(None, looks);
        assert_eq!(
            shapes(Some(line_for(&first.filter_name())), looks),
            none + 1
        );
        // A line of a course that happens to be called like the part, and one the part was not given.
        assert_eq!(shapes(Some(line_for(&first.name)), looks), none);
        assert_eq!(shapes(Some(line_for("Course A")), looks), none);
    }
}

/// A closed line of the course symbols, 0.5 mm wide.
fn outline(path: Vec<Pt>) -> Shape {
    Shape::Stroke {
        path,
        closed: true,
        width: 0.5,
        cap: Cap::Flat,
        join: Join::Miter,
    }
}

/// A whole circle: 72 points from +x towards +y.
fn full_circle((x, y): Pt, r: f64) -> Shape {
    let point = |i: i32| {
        let a = f64::from(5 * i).to_radians();
        (x + r * a.cos(), y + r * a.sin())
    };
    outline((0..72).map(point).collect())
}

/// A leg without gaps, 0.5 mm wide.
fn leg_line(from: Pt, to: Pt) -> Shape {
    Shape::Stroke {
        path: vec![from, to],
        closed: false,
        width: 0.5,
        cap: Cap::Flat,
        join: Join::Round,
    }
}

/// `got` is `want`, with the points of the paths within a millionth of a mm.
fn assert_shapes(got: &[Shape], want: &[Shape]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let (mut g, mut w) = (g.clone(), w.clone());
        if let (Shape::Stroke { path: a, .. }, Shape::Stroke { path: b, .. }) = (&mut g, &mut w) {
            assert_eq!(a.len(), b.len(), "shape {i}");
            for (p, q) in a.iter().zip(b.iter()) {
                assert!(near(*p, *q), "shape {i}: {p:?} is not {q:?}");
            }
            // Compared; what is left is the kind of line.
            a.clear();
            b.clear();
        }
        assert_eq!(g, w, "shape {i}");
    }
}

#[test]
fn a_whole_course_with_an_exchange_draws_as_before() {
    let e = an_event();
    let mut c = course(CourseKind::Normal, &["S1", "31", "32", "F1"]);
    c.stops[2].kind = Some(ControlKind::MapExchange);
    let o = draw(&c, &e);
    // The corners of a triangle with sides of 7 mm lie 4.041452 mm from its centre.
    assert_shapes(
        &o.lower,
        &[
            // The start points east, to 31.
            outline(vec![
                (4.041451884, 0.0),
                (-2.020725942, 3.5),
                (-2.020725942, -3.5),
            ]),
            full_circle((50.0, 0.0), 3.0),
            full_circle((50.0, 50.0), 3.0),
            full_circle((-50.0, 50.0), 2.0),
            full_circle((-50.0, 50.0), 3.0),
            leg_line((4.041451884, 0.0), (47.0, 0.0)),
            leg_line((50.0, 3.0), (50.0, 47.0)),
            leg_line((47.0, 50.0), (-47.0, 50.0)),
        ],
    );
    // The exchange points west, to the finish.
    assert_shapes(
        &o.upper,
        &[outline(vec![
            (45.958548116, 50.0),
            (52.020725942, 46.5),
            (52.020725942, 53.5),
        ])],
    );
    assert!(o.own.is_empty());
}

#[test]
fn an_exchange_that_ends_a_whole_course_keeps_its_triangle() {
    let e = an_event();
    for code in ["32", "X1"] {
        let mut c = course(CourseKind::Normal, &["S1", "31", code]);
        c.stops[2].kind = Some(ControlKind::MapExchange);
        assert_eq!(triangles(&draw(&c, &e).upper).len(), 1, "{code}");
        assert_eq!(stop_symbols(&c, &e, page, &sizes(), 1.0).len(), 3, "{code}");
    }
    // The last part of a course that ends with an exchange: nothing follows, so the triangle stays too.
    let mut c = exchange_at_a_control();
    c.stops[3].kind = Some(ControlKind::MapExchange);
    c.stops.pop();
    c.legs.pop();
    let [_, last] = halves(&c, &e, false);
    assert_eq!(triangles(&draw(&last, &e).upper), [(50, 50), (0, 50)]);
}
