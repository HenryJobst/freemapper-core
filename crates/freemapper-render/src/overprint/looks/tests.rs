// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::overprint::tests::{course, event, sizes};
use crate::overprint::{ScoreLabelStyle, overprint_styled, overprint_with_looks};
use freemapper_course::{CourseFilter, CourseKind};

const ALL: CourseFilter = CourseFilter::All;

fn at(x: i32, y: i32) -> MapCoord {
    MapCoord::new(x * 1000, y * 1000)
}

/// Page mm are map mm.
fn page(c: MapCoord) -> Pt {
    (f64::from(c.x) / 1000.0, f64::from(c.y) / 1000.0)
}

fn drawn_at(
    special: Special<MapCoord>,
    styles: &SpecialStyles,
    images: &BTreeMap<usize, Arc<RasterImage>>,
    geometry: f64,
    factor: f64,
) -> Overprint {
    overprint_with_looks(
        &course(CourseKind::Normal, &[]),
        &event(Vec::new(), vec![special]),
        &[],
        |c| (page(c).0 * geometry, page(c).1 * geometry),
        &sizes(),
        factor,
        ScoreLabelStyle::Code,
        Some(SpecialLooks { styles, images }),
    )
}

fn drawn(special: Special<MapCoord>, styles: &SpecialStyles) -> Overprint {
    drawn_at(special, styles, &BTreeMap::new(), 1.0, 1.0)
}

fn line_look(look: LineAppearance) -> SpecialStyles {
    SpecialStyles {
        lines: BTreeMap::from([(0, look)]),
        ..SpecialStyles::default()
    }
}

fn text_look(look: TextStyle) -> SpecialStyles {
    SpecialStyles {
        texts: BTreeMap::from([(0, look)]),
        ..SpecialStyles::default()
    }
}

fn a_line() -> Special<MapCoord> {
    Special::Line {
        id: None,
        path: vec![at(0, 0), at(10, 0)],
        courses: ALL,
    }
}

fn a_text(text: &str, size_mm: f64) -> Special<MapCoord> {
    Special::Text {
        id: None,
        pt: at(5, 5),
        text: text.into(),
        size_mm,
        courses: ALL,
    }
}

fn stroke(shape: &Shape) -> (&[Pt], f64, bool) {
    match shape {
        Shape::Stroke {
            path,
            width,
            closed,
            ..
        } => (path, *width, *closed),
        other => panic!("a stroke, got {other:?}"),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn extent(path: &[Pt]) -> (Pt, Pt) {
    path.iter().fold(
        ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)),
        |(lo, hi), p| {
            (
                (lo.0.min(p.0), lo.1.min(p.1)),
                (hi.0.max(p.0), hi.1.max(p.1)),
            )
        },
    )
}

#[test]
fn a_line_goes_to_the_layer_and_colour_of_its_look() {
    let look = |color| LineAppearance {
        color,
        width_mm: 1.2,
        ..LineAppearance::default()
    };
    let upper = drawn(a_line(), &line_look(look(SpecialColor::Purple)));
    assert_eq!((upper.upper.len(), upper.lower.len()), (1, 0));
    assert!(near(stroke(&upper.upper[0]).1, 1.2));
    let lower = drawn(a_line(), &line_look(look(SpecialColor::LowerPurple)));
    assert_eq!((lower.upper.len(), lower.lower.len()), (0, 1));
    let green = SpecialColor::Cmyk {
        c: 1.0,
        m: 0.0,
        y: 1.0,
        k: 0.25,
    };
    let own = drawn(a_line(), &line_look(look(green)));
    assert!(own.upper.is_empty() && own.lower.is_empty() && !own.is_empty());
    assert!(matches!(&own.own[..], [SheetItem::Shape { colour, .. }]
        if colour.cmyk == [1.0, 0.0, 1.0, 0.25]));
}

#[test]
fn a_look_scales_with_the_map_and_a_symbol_with_the_course() {
    let line = drawn_at(
        a_line(),
        &SpecialStyles::default(),
        &BTreeMap::new(),
        2.0,
        1.5,
    );
    assert!(near(stroke(&line.upper[0]).1, 0.7), "0.35 mm on the map");
    let mark = Special::RegistrationMark {
        id: None,
        pt: at(10, 10),
        courses: ALL,
    };
    let mark = drawn_at(mark, &SpecialStyles::default(), &BTreeMap::new(), 2.0, 1.5);
    let (path, width, _) = stroke(&mark.upper[0]);
    assert!(near(width, 0.15));
    assert_eq!(extent(path), ((17.0, 20.0), (23.0, 20.0)));
}

#[test]
fn a_double_line_has_the_gap_between_its_strokes() {
    let styles = line_look(LineAppearance {
        kind: LineKind::Double,
        width_mm: 0.4,
        gap_mm: Some(1.0),
        ..LineAppearance::default()
    });
    let o = drawn(a_line(), &styles);
    let ys: Vec<f64> = o.upper.iter().map(|s| stroke(s).0[0].1).collect();
    assert_eq!(ys.len(), 2);
    assert!(near((ys[0] - ys[1]).abs(), 1.4), "{ys:?}");
    let square = Special::Rectangle {
        id: None,
        from: at(0, 10),
        to: at(20, 0),
        corner_radius_mm: 0.0,
        courses: ALL,
    };
    let o = drawn(square, &styles);
    let (a, b) = (stroke(&o.upper[0]), stroke(&o.upper[1]));
    assert!(a.2 && b.2);
    let (outer, inner) = (extent(a.0), extent(b.0));
    assert!(near(outer.0.0, -0.7) && near(outer.1.1, 10.7));
    assert!(near(inner.0.0, 0.7) && near(inner.1.1, 9.3));
}

#[test]
fn a_parallel_line_follows_its_corners_and_cuts_a_spike() {
    let corner = symbols::parallel(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], 1.0);
    assert_eq!(corner.len(), 3);
    assert!(
        near(corner[1].0, 11.0) && near(corner[1].1, -1.0),
        "{corner:?}"
    );
    let spike = symbols::parallel(&[(0.0, 0.0), (10.0, 0.0), (0.0, 0.1)], 1.0);
    assert_eq!(spike.len(), 4);
    assert!(spike.iter().all(|p| p.0 < 11.1), "{spike:?}");
    assert_eq!(symbols::parallel(&[(1.0, 1.0), (1.0, 1.0)], 1.0).len(), 1);
}

#[test]
fn a_dashed_line_has_dashes_and_without_a_dash_length_it_is_whole() {
    let look = LineAppearance {
        kind: LineKind::Dashed,
        gap_mm: Some(1.0),
        dash_mm: Some(2.0),
        ..LineAppearance::default()
    };
    assert_eq!(drawn(a_line(), &line_look(look)).upper.len(), 4);
    let ellipse = Special::Ellipse {
        id: None,
        from: at(0, 0),
        to: at(10, 10),
        courses: ALL,
    };
    // The circumference is 31.4 mm: a dash starts every 3 mm.
    assert_eq!(drawn(ellipse, &line_look(look)).upper.len(), 11);
    let bare = LineAppearance {
        dash_mm: None,
        ..look
    };
    assert_eq!(drawn(a_line(), &line_look(bare)).upper.len(), 1);
}

#[test]
fn a_rectangle_has_the_corner_radius_of_the_file() {
    let boxed = |corner_radius_mm| {
        let special = Special::Rectangle {
            id: None,
            from: at(0, 10),
            to: at(20, 0),
            corner_radius_mm,
            courses: ALL,
        };
        drawn(special, &SpecialStyles::default())
    };
    let round = boxed(2.0);
    let (path, _, closed) = stroke(&round.upper[0]);
    assert!(closed);
    let (lo, hi) = extent(path);
    assert!(near(lo.0, 0.0) && near(lo.1, 0.0) && near(hi.0, 20.0) && near(hi.1, 10.0));
    let to_corner = path.iter().map(|p| p.0.hypot(p.1)).fold(f64::MAX, f64::min);
    assert!(near(to_corner, 2.0 * (2f64.sqrt() - 1.0)), "{to_corner}");
    assert_eq!(stroke(&boxed(0.0).upper[0]).0.len(), 4);
    // More than half a side makes half circles.
    let (lo, hi) = extent(stroke(&boxed(50.0).upper[0]).0);
    assert!(near(lo.0, 0.0) && near(hi.0, 20.0));
}

#[test]
fn a_text_has_the_digit_height_face_and_colour_of_its_look() {
    let look = TextStyle {
        bold: true,
        italic: true,
        color: Some(SpecialColor::Black),
        ..TextStyle::default()
    };
    let o = drawn(a_text("8\n9", 4.0), &text_look(look));
    assert!(o.upper.is_empty());
    assert_eq!(o.own.len(), 2);
    let SheetItem::Shape {
        colour,
        shape: Shape::Text {
            size, bold, italic, ..
        },
    } = &o.own[0]
    else {
        panic!("{:?}", o.own)
    };
    assert_eq!(*colour, DirectColour::BLACK);
    assert!(*bold && *italic);
    assert!(near(size * fonts::cap_height(fonts::face(true, true)), 4.0));
}

#[test]
fn an_auto_sized_text_fills_its_box_without_leaving_it() {
    let size = |text: &str, box_mm| {
        let look = TextStyle {
            auto_size: true,
            box_mm: Some(box_mm),
            ..TextStyle::default()
        };
        let o = drawn(a_text(text, box_mm.1), &text_look(look));
        match &o.upper[0] {
            Shape::Text { size, .. } => *size,
            other => panic!("{other:?}"),
        }
    };
    let face = fonts::face(false, false);
    let narrow = size("a long text", (10.0, 50.0));
    assert!(near(narrow * fonts::text_width("a long text", face), 10.0));
    let low = size("a\nb", (500.0, 10.0));
    assert!(near(low * 2.0 * fonts::LINE_SPACING, 10.0));
}

#[test]
fn an_optional_crossing_turns_counter_clockwise_and_stretches() {
    let crossing = |orientation_deg, stretch| {
        let special = Special::OptionalCrossing {
            id: None,
            pt: at(0, 0),
            orientation_deg,
            stretch,
            courses: ALL,
        };
        let o = drawn(special, &SpecialStyles::default());
        assert_eq!((o.lower.len(), o.upper.len()), (2, 0));
        o.lower
    };
    // Upright: 4 mm high and two lines side by side.
    let (lo, hi) = extent(stroke(&crossing(0.0, None)[0]).0);
    assert!(near(hi.1 - lo.1, 4.0) && hi.0 - lo.0 < 1.0);
    let (lo, hi) = extent(stroke(&crossing(0.0, Some(3.0))[0]).0);
    assert!(near(hi.1 - lo.1, 7.0));
    // A quarter turn lays it down; an eighth counter-clockwise points its upper end to the left.
    let (lo, hi) = extent(stroke(&crossing(90.0, None)[0]).0);
    assert!(near(hi.0 - lo.0, 4.0));
    let turned = crossing(45.0, None);
    let ends: Vec<Pt> = turned
        .iter()
        .flat_map(|s| {
            let p = stroke(s).0;
            [p[0], p[p.len() - 1]]
        })
        .filter(|p| p.1 < 0.0)
        .collect();
    let middle = ends.iter().map(|p| p.0).sum::<f64>() / ends.len() as f64;
    assert!(middle < -1.0, "{ends:?}");
}

#[test]
fn a_construction_is_half_purple_with_a_thin_border() {
    let special = Special::TemporaryConstruction {
        id: None,
        rings: vec![vec![at(0, 0), at(10, 0), at(10, 10)]],
        courses: ALL,
    };
    let o = drawn(special, &SpecialStyles::default());
    assert_eq!(o.tinted.len(), 1);
    assert!(near(o.tinted[0].share, 0.5));
    let (path, width, closed) = stroke(&o.upper[0]);
    assert!(closed && near(width, 0.1) && path.len() == 3);
}

#[test]
fn an_image_fills_its_box_below_coloured_shapes() {
    let image = Arc::new(RasterImage::new(1, 1, vec![255, 0, 0], None).unwrap());
    let special = Special::Image {
        id: None,
        from: at(20, 0),
        to: at(0, 10),
        format: "png".into(),
        data_base64: String::new(),
        courses: ALL,
    };
    let styles = SpecialStyles {
        lines: BTreeMap::from([(
            0,
            LineAppearance {
                color: SpecialColor::Black,
                ..LineAppearance::default()
            },
        )]),
        ..SpecialStyles::default()
    };
    let o = overprint_with_looks(
        &course(CourseKind::Normal, &[]),
        &event(Vec::new(), vec![a_line(), special.clone()]),
        &[],
        page,
        &sizes(),
        1.0,
        ScoreLabelStyle::Code,
        Some(SpecialLooks {
            styles: &styles,
            images: &BTreeMap::from([(1, image)]),
        }),
    );
    assert!(
        matches!(&o.own[..], [SheetItem::Image { rect, .. }, SheetItem::Shape { .. }]
        if *rect == PaperBox { min: (0.0, 0.0), max: (20.0, 10.0) })
    );
    // Not decoded: nothing to draw.
    assert!(drawn(special, &SpecialStyles::default()).is_empty());
}

#[test]
fn another_course_shows_nothing_and_the_plain_drawing_stays() {
    let elsewhere = Special::RegistrationMark {
        id: None,
        pt: at(0, 0),
        courses: CourseFilter::Only(vec!["Another".into()]),
    };
    assert!(drawn(elsewhere, &SpecialStyles::default()).is_empty());
    let everywhere = Special::RegistrationMark {
        id: None,
        pt: at(0, 0),
        courses: ALL,
    };
    let plain = overprint_styled(
        &course(CourseKind::Normal, &[]),
        &event(Vec::new(), vec![everywhere, a_line()]),
        &[],
        page,
        &sizes(),
        1.0,
        ScoreLabelStyle::Code,
    );
    assert_eq!((plain.lower.len(), plain.upper.len()), (1, 0));
    // Kinds without a look are drawn as before.
    let water = Special::Water {
        id: None,
        pt: at(0, 0),
        courses: ALL,
    };
    assert!(!drawn(water, &SpecialStyles::default()).lower.is_empty());
}

/// A stretch from a hostile file: the curves stay a few points long and every number finite.
#[test]
fn an_absurd_stretch_costs_no_more_than_a_plain_crossing() {
    for stretch in [1e5, 1e300, f64::MAX, f64::INFINITY, f64::NAN] {
        let special = Special::OptionalCrossing {
            id: None,
            pt: at(0, 0),
            orientation_deg: 30.0,
            stretch: Some(stretch),
            courses: ALL,
        };
        let o = drawn(special, &SpecialStyles::default());
        for shape in &o.lower {
            let (path, _, _) = stroke(shape);
            assert!(path.len() < 200, "{stretch}: {} points", path.len());
            assert!(path.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
            let (lo, hi) = extent(path);
            assert!(hi.1 - lo.1 < 2_000.0, "{stretch}");
        }
    }
}
