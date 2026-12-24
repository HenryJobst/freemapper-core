// SPDX-License-Identifier: AGPL-3.0-or-later

//! The course symbols as shapes in page mm (y down). Sizes come in already multiplied by the symbol
//! factor. The point symbols (crossing point, first aid, water) and the area hatches follow the course
//! symbols of OOM's ISSprOM 2019 and ISOM 2017 sets (freemapper-omap's `assets/symbol-sets/`, the forest
//! test map).

use std::f64::consts::{FRAC_PI_4, PI};
use std::sync::Arc;

use crate::fonts;
use crate::geometry::flatten_cubic;
use crate::page::{Cap, FillRule, Join, Pt, Shape};

/// Segments of a full circle; an arc gets one per this many degrees or part of it.
const CIRCLE_SEGMENTS: usize = 72;
const DEG_PER_SEGMENT: f64 = 360.0 / CIRCLE_SEGMENTS as f64;

/// Counts the repeated elements (hatch lines, dashes, crosses) an overprint draws, so a hostile special
/// object cannot fill memory ([`super::MAX_REPEATS`]).
pub(super) struct Budget {
    left: usize,
    pub(super) cut: bool,
}

impl Budget {
    pub(super) fn new(units: usize) -> Self {
        Budget {
            left: units,
            cut: false,
        }
    }

    /// Takes one unit; `false` (and `cut` set) when none is left.
    fn take(&mut self) -> bool {
        if self.left == 0 {
            self.cut = true;
            return false;
        }
        self.left -= 1;
        true
    }
}

pub(super) fn dist(a: Pt, b: Pt) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The direction from `a` to `b` in radians (page frame: from +x towards +y), `None` when they coincide.
pub(super) fn direction(a: Pt, b: Pt) -> Option<f64> {
    let d = (b.0 - a.0, b.1 - a.1);
    (d.0.hypot(d.1) > 1e-9).then(|| d.1.atan2(d.0))
}

/// The direction of the path `points` at its inner point `i`: midway between the directions of the two stretches
/// that meet there. `None` when neither has a length or they turn back on each other.
pub(super) fn direction_at(points: &[Pt], i: usize) -> Option<f64> {
    let unit = |a: Pt, b: Pt| direction(a, b).map_or((0.0, 0.0), |d| (d.cos(), d.sin()));
    let before = unit(*points.get(i.checked_sub(1)?)?, *points.get(i)?);
    let after = unit(points[i], *points.get(i + 1)?);
    direction((0.0, 0.0), (before.0 + after.0, before.1 + after.1))
}

/// A bar `length` long and `width` wide, centred on `centre`, across the direction `along`.
pub(super) fn bar(centre: Pt, length: f64, along: f64, width: f64) -> Shape {
    let across = along + PI / 2.0;
    line(
        vec![
            polar(centre, -length / 2.0, across),
            polar(centre, length / 2.0, across),
        ],
        width,
    )
}

fn polar(centre: Pt, r: f64, angle: f64) -> Pt {
    (centre.0 + r * angle.cos(), centre.1 + r * angle.sin())
}

fn stroke(path: Vec<Pt>, closed: bool, width: f64) -> Shape {
    Shape::Stroke {
        path,
        closed,
        width,
        cap: Cap::Flat,
        join: Join::Miter,
    }
}

/// An open line with flat ends and round bends (legs, routes, boundaries).
pub(super) fn line(path: Vec<Pt>, width: f64) -> Shape {
    Shape::Stroke {
        path,
        closed: false,
        width,
        cap: Cap::Flat,
        join: Join::Round,
    }
}

/// A closed stroke along `path`.
pub(super) fn ring(path: Vec<Pt>, width: f64) -> Shape {
    stroke(path, true, width)
}

/// The box between two opposite corners with corners rounded by `radius` (at most half a side).
pub(super) fn rounded_box(a: Pt, b: Pt, radius: f64) -> Vec<Pt> {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    let r = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    if r.is_nan() || r <= 0.0 {
        return vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    }
    let quarter = CIRCLE_SEGMENTS / 4;
    let corners = [
        ((x0 + r, y0 + r), 2),
        ((x1 - r, y0 + r), 3),
        ((x1 - r, y1 - r), 0),
        ((x0 + r, y1 - r), 1),
    ];
    corners
        .into_iter()
        .flat_map(|(centre, quadrant)| {
            (0..=quarter).map(move |i| {
                let step = (quadrant * quarter + i) as f64;
                polar(centre, r, (step * DEG_PER_SEGMENT).to_radians())
            })
        })
        .collect()
}

/// `path` moved sideways by `by` (to the left as seen on paper for a positive value). A corner keeps its shape
/// up to twice the distance; a sharper one is cut off flat.
pub(super) fn parallel(path: &[Pt], by: f64) -> Vec<Pt> {
    let mut points: Vec<Pt> = path.to_vec();
    points.dedup_by(|a, b| dist(*a, *b) <= 1e-9);
    if by == 0.0 || points.len() < 2 {
        return points;
    }
    let normals: Vec<Pt> = points
        .windows(2)
        .map(|w| {
            let d = dist(w[0], w[1]);
            ((w[1].1 - w[0].1) / d, (w[0].0 - w[1].0) / d)
        })
        .collect();
    let at = |p: Pt, n: Pt, len: f64| (p.0 + n.0 * len, p.1 + n.1 * len);
    let mut out = vec![at(points[0], normals[0], by)];
    for (i, n) in normals.windows(2).enumerate() {
        let p = points[i + 1];
        let sum = (n[0].0 + n[1].0, n[0].1 + n[1].1);
        let square = sum.0 * sum.0 + sum.1 * sum.1;
        // The corner lies 2 / |sum| times the distance away.
        if square >= 1.0 {
            out.push(at(p, sum, 2.0 * by / square));
        } else {
            out.extend([at(p, n[0], by), at(p, n[1], by)]);
        }
    }
    out.push(at(points[points.len() - 1], normals[normals.len() - 1], by));
    out
}

/// The outline of the box between two opposite corners, a closed stroke of the four corners. Purple Pen's
/// rectangles are axis-parallel; the corner radius of the file is drawn with
/// [`super::SpecialLooks`] only.
pub(super) fn rectangle(a: Pt, b: Pt, width: f64) -> Shape {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    stroke(vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)], true, width)
}

/// The ellipse inscribed in the box between two opposite corners, a closed stroke of
/// [`CIRCLE_SEGMENTS`] points; its four extremes lie on the sides of the box.
pub(super) fn ellipse(a: Pt, b: Pt, width: f64) -> Shape {
    stroke(ellipse_path(a, b), true, width)
}

pub(super) fn ellipse_path(a: Pt, b: Pt) -> Vec<Pt> {
    let centre = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let (rx, ry) = ((a.0 - b.0).abs() / 2.0, (a.1 - b.1).abs() / 2.0);
    (0..CIRCLE_SEGMENTS)
        .map(|i| {
            let t = (i as f64 * DEG_PER_SEGMENT).to_radians();
            (centre.0 + rx * t.cos(), centre.1 + ry * t.sin())
        })
        .collect()
}

/// The angle ranges in `[0, 360)` that `gaps` (degrees from +x towards +y) leave of a circle, merged.
fn kept_arcs(gaps: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut cut: Vec<(f64, f64)> = Vec::new();
    for &(a, b) in gaps {
        if !(a.is_finite() && b.is_finite()) || b <= a {
            continue;
        }
        if b - a >= 360.0 {
            return Vec::new();
        }
        let start = a.rem_euclid(360.0);
        let end = start + (b - a);
        if end > 360.0 {
            cut.push((start, 360.0));
            cut.push((0.0, end - 360.0));
        } else {
            cut.push((start, end));
        }
    }
    cut.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut kept = Vec::new();
    let mut at = 0.0;
    for (a, b) in cut {
        if a > at {
            kept.push((at, a));
        }
        at = f64::max(at, b);
    }
    if at < 360.0 {
        kept.push((at, 360.0));
    }
    // An arc across +x: join its two halves.
    if kept.len() > 1 && kept[0].0 == 0.0 && kept[kept.len() - 1].1 == 360.0 {
        let last = kept.pop().unwrap();
        kept[0] = (last.0, kept[0].1 + 360.0);
    }
    kept
}

/// A circle of centre-line radius `r`, without the angle ranges `gaps`: one closed stroke when there are
/// none, else one open arc per piece left.
pub(super) fn circle(centre: Pt, r: f64, width: f64, gaps: &[(f64, f64)]) -> Vec<Shape> {
    let kept = kept_arcs(gaps);
    if kept == [(0.0, 360.0)] {
        let path = (0..CIRCLE_SEGMENTS)
            .map(|i| polar(centre, r, i as f64 * DEG_PER_SEGMENT.to_radians()))
            .collect();
        return vec![stroke(path, true, width)];
    }
    kept.into_iter()
        .map(|(a, b)| {
            let n = ((b - a) / DEG_PER_SEGMENT).ceil().max(1.0) as usize;
            let path = (0..=n)
                .map(|i| polar(centre, r, (a + (b - a) * i as f64 / n as f64).to_radians()))
                .collect();
            stroke(path, false, width)
        })
        .collect()
}

/// A filled circle.
pub(super) fn disc(centre: Pt, r: f64) -> Shape {
    let ring = (0..CIRCLE_SEGMENTS)
        .map(|i| polar(centre, r, i as f64 * DEG_PER_SEGMENT.to_radians()))
        .collect();
    Shape::Fill {
        rings: vec![ring],
        rule: FillRule::EvenOdd,
    }
}

/// The circumradius of an equilateral triangle of side `side`: where a leg leaves the start.
pub(super) fn triangle_radius(side: f64) -> f64 {
    side / 3f64.sqrt()
}

/// An equilateral triangle of side `side` centred on `centre`, a corner pointing at `towards`.
pub(super) fn triangle(centre: Pt, side: f64, towards: f64, width: f64) -> Shape {
    let r = triangle_radius(side);
    let path = (0..3)
        .map(|i| polar(centre, r, towards + f64::from(i) * 2.0 * PI / 3.0))
        .collect();
    stroke(path, true, width)
}

/// Lengths along `points` from its start, one per point.
fn cumulative(points: &[Pt]) -> Vec<f64> {
    let mut cum = Vec::with_capacity(points.len());
    let mut s = 0.0;
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            s += dist(points[i - 1], *p);
        }
        cum.push(s);
    }
    cum
}

pub(super) fn length(points: &[Pt]) -> f64 {
    cumulative(points).last().copied().unwrap_or(0.0)
}

fn point_at(points: &[Pt], cum: &[f64], s: f64) -> Pt {
    let i = cum.partition_point(|&c| c <= s).clamp(1, points.len() - 1);
    let (a, b) = (points[i - 1], points[i]);
    let seg = cum[i] - cum[i - 1];
    let t = if seg > 0.0 {
        (s - cum[i - 1]) / seg
    } else {
        0.0
    };
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// The part of `points` between the lengths `a` and `b` along it.
fn between(points: &[Pt], cum: &[f64], a: f64, b: f64) -> Vec<Pt> {
    let mut out = vec![point_at(points, cum, a)];
    for (p, c) in points.iter().zip(cum) {
        if *c > a && *c < b {
            out.push(*p);
        }
    }
    out.push(point_at(points, cum, b));
    out
}

/// `[from, to]` without the ranges `gaps`.
fn without(from: f64, to: f64, gaps: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut gaps: Vec<(f64, f64)> = gaps
        .iter()
        .copied()
        .filter(|(a, b)| a.is_finite() && b.is_finite() && b > a)
        .collect();
    gaps.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = Vec::new();
    let mut at = from;
    for (a, b) in gaps {
        if a > at {
            out.push((at, a.min(to)));
        }
        at = at.max(b);
        if at >= to {
            break;
        }
    }
    if at < to {
        out.push((at, to));
    }
    out.retain(|(a, b)| b - a > 1e-9);
    out
}

/// The pieces of `points` from length `from` to length `to`, minus the length ranges `gaps`.
pub(super) fn pieces(points: &[Pt], from: f64, to: f64, gaps: &[(f64, f64)]) -> Vec<Vec<Pt>> {
    let cum = cumulative(points);
    without(from, to, gaps)
        .into_iter()
        .map(|(a, b)| between(points, &cum, a, b))
        .collect()
}

/// `points` as dashes of `dash` with gaps of `gap`, starting with a dash.
pub(super) fn dashes(
    points: &[Pt],
    dash: f64,
    gap: f64,
    width: f64,
    budget: &mut Budget,
) -> Vec<Shape> {
    let cum = cumulative(points);
    let total = cum.last().copied().unwrap_or(0.0);
    let period = dash + gap;
    let mut out = Vec::new();
    if period.is_nan() || period <= 0.0 || dash.is_nan() || dash <= 0.0 {
        return out;
    }
    let mut at = 0.0;
    while at < total - 1e-9 {
        if !budget.take() {
            break;
        }
        out.push(line(
            between(points, &cum, at, (at + dash).min(total)),
            width,
        ));
        at += period;
    }
    out
}

/// An X of two strokes of length `size` across `centre`, at 45° to `angle`.
pub(super) fn cross(centre: Pt, size: f64, angle: f64, width: f64) -> [Shape; 2] {
    let arm = |a: f64| {
        stroke(
            vec![
                polar(centre, size / 2.0, a),
                polar(centre, size / 2.0, a + PI),
            ],
            false,
            width,
        )
    };
    [arm(angle + FRAC_PI_4), arm(angle - FRAC_PI_4)]
}

/// Crosses spread evenly along `points`, one in the middle of each of `n` equal parts, `n` the length
/// divided by `spacing`, rounded, at least one.
pub(super) fn crosses_along(
    points: &[Pt],
    size: f64,
    spacing: f64,
    width: f64,
    budget: &mut Budget,
) -> Vec<Shape> {
    let cum = cumulative(points);
    let total = cum.last().copied().unwrap_or(0.0);
    let n = (total / spacing).round().clamp(1.0, 1e9) as usize;
    let mut out = Vec::new();
    for i in 0..n {
        if !budget.take() {
            break;
        }
        let s = total * (i as f64 + 0.5) / n as f64;
        let at = point_at(points, &cum, s);
        let ahead = point_at(points, &cum, (s + 1e-3).min(total));
        let behind = point_at(points, &cum, (s - 1e-3).max(0.0));
        let angle = direction(behind, ahead).unwrap_or(0.0);
        out.extend(cross(at, size, angle, width));
    }
    out
}

/// The length along `points` at which the path first leaves the circle of radius `r` around its first point:
/// a bend inside the circle does not count. The whole length when the path never leaves it.
pub(super) fn exit_length(points: &[Pt], r: f64) -> f64 {
    let Some(&centre) = points.first() else {
        return 0.0;
    };
    if r <= 0.0 {
        return 0.0;
    }
    let mut along = 0.0;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let seg = dist(a, b);
        if dist(b, centre) >= r {
            // `a` lies inside: the one root of |a + t (b - a) - centre| = r with t in [0, 1].
            let d = (b.0 - a.0, b.1 - a.1);
            let f = (a.0 - centre.0, a.1 - centre.1);
            let qa = d.0 * d.0 + d.1 * d.1;
            let qb = 2.0 * (f.0 * d.0 + f.1 * d.1);
            let qc = f.0 * f.0 + f.1 * f.1 - r * r;
            let t = (-qb + (qb * qb - 4.0 * qa * qc).max(0.0).sqrt()) / (2.0 * qa);
            return along + t.clamp(0.0, 1.0) * seg;
        }
        along += seg;
    }
    along
}

/// A symbol drawn in OOM's µm around the origin, as Bézier paths (`true`: the next three points are a
/// curve), placed at `centre`, turned by `angle` and scaled by `scale` mm per µm.
fn oom_path(path: &[(f64, f64, bool)], centre: Pt, angle: f64, scale: f64) -> Vec<Pt> {
    let (sin, cos) = angle.sin_cos();
    let place = |x: f64, y: f64| {
        let (x, y) = (x * scale, y * scale);
        (centre.0 + x * cos - y * sin, centre.1 + x * sin + y * cos)
    };
    let mut out = vec![place(path[0].0, path[0].1)];
    let mut i = 0;
    while i + 1 < path.len() {
        if path[i].2 && i + 3 < path.len() {
            let [p0, p1, p2, p3] = [0, 1, 2, 3].map(|k| place(path[i + k].0, path[i + k].1));
            flatten_cubic(p0, p1, p2, p3, &mut out, 0);
            i += 3;
        } else {
            out.push(place(path[i + 1].0, path[i + 1].1));
            i += 1;
        }
    }
    out
}

/// Crossing point (ISSprOM 710.1): two lines curving outwards on either side of the way through, which
/// runs along `angle`. `size` is the length of the lines.
pub(super) fn crossing_point(centre: Pt, size: f64, angle: f64, width: f64) -> Vec<Shape> {
    let scale = size / 3000.0;
    [1.0, -1.0]
        .map(|side| {
            let y = |v: f64| side * v;
            let path = [
                (-1500.0, y(950.0), true),
                (-500.0, y(675.0), false),
                (500.0, y(675.0), false),
                (1500.0, y(950.0), false),
            ];
            stroke(oom_path(&path, centre, angle, scale), false, width)
        })
        .into()
}

/// [`crossing_point`] with a straight stretch of `stretch` mm between the two halves of each line.
pub(super) fn stretched_crossing_point(
    centre: Pt,
    size: f64,
    angle: f64,
    stretch: f64,
    width: f64,
) -> Vec<Shape> {
    if stretch <= 0.0 || size <= 0.0 {
        return crossing_point(centre, size, angle, width);
    }
    let scale = size / 3000.0;
    let h = stretch / 2.0 / scale;
    // The curve of `crossing_point` cut in the middle.
    [1.0, -1.0]
        .map(|side| {
            let y = |v: f64| side * v;
            let path = [
                (-1500.0 - h, y(950.0), true),
                (-1000.0 - h, y(812.5), false),
                (-500.0 - h, y(743.75), false),
                (-h, y(743.75), false),
                (h, y(743.75), true),
                (500.0 + h, y(743.75), false),
                (1000.0 + h, y(812.5), false),
                (1500.0 + h, y(950.0), false),
            ];
            stroke(oom_path(&path, centre, angle, scale), false, width)
        })
        .into()
}

/// An upright cross of two bars `length` long and `bar` wide, as the registration mark.
pub(super) fn upright_cross(centre: Pt, length: f64, bar: f64) -> Vec<Shape> {
    first_aid(centre, length, bar)
}

/// First aid (ISOM 2017-2 712): an upright cross of two bars `length` long and `bar` wide.
pub(super) fn first_aid(centre: Pt, length: f64, bar: f64) -> Vec<Shape> {
    let h = length / 2.0;
    vec![
        stroke(
            vec![(centre.0 - h, centre.1), (centre.0 + h, centre.1)],
            false,
            bar,
        ),
        stroke(
            vec![(centre.0, centre.1 - h), (centre.0, centre.1 + h)],
            false,
            bar,
        ),
    ]
}

/// Refreshment point (ISOM 2017-2 713): a cup `size` wide and high outside its line of `width`. The shape is
/// OOM's (forest set), stretched to that outside measure.
pub(super) fn water(centre: Pt, size: f64, width: f64) -> Vec<Shape> {
    // OOM's cup spans x ±1340 and y -1770..1605 µm at its line centres (the bottom curve peaks at 1605).
    let inner = (size - width).max(0.0);
    let sy = inner / 3375.0;
    let centre = (centre.0, centre.1 - (1605.0 - 1770.0) / 2.0 * sy);
    let paths: [&[(f64, f64, bool)]; 4] = [
        &[(-1340.0, -1395.0, false), (-820.0, 1380.0, false)],
        &[(1340.0, -1395.0, false), (820.0, 1380.0, false)],
        &[
            (0.0, -1770.0, true),
            (600.0, -1770.0, false),
            (1200.0, -1620.0, false),
            (1340.0, -1395.0, true),
            (1200.0, -1170.0, false),
            (600.0, -1020.0, false),
            (0.0, -1020.0, true),
            (-600.0, -1020.0, false),
            (-1200.0, -1170.0, false),
            (-1340.0, -1395.0, true),
            (-1200.0, -1620.0, false),
            (-600.0, -1770.0, false),
            (0.0, -1770.0, false),
        ],
        &[
            (-820.0, 1380.0, true),
            (-680.0, 1680.0, false),
            (680.0, 1680.0, false),
            (820.0, 1380.0, false),
        ],
    ];
    paths
        .iter()
        .map(|p| {
            let stretched: Vec<(f64, f64, bool)> = p
                .iter()
                .map(|&(x, y, c)| (x * 3375.0 / 2680.0, y, c))
                .collect();
            line(oom_path(&stretched, centre, 0.0, sy), width)
        })
        .collect()
}

/// Parallel lines `width` wide, `spacing` apart, in each direction of `angles` (radians), clipped to
/// `rings` (even-odd). The lines of one area share their clip outline.
pub(super) fn hatch(
    rings: Vec<Vec<Pt>>,
    angles: &[f64],
    spacing: f64,
    width: f64,
    budget: &mut Budget,
) -> Vec<Shape> {
    let all: Vec<Pt> = rings.iter().flatten().copied().collect();
    if all.is_empty() || spacing.is_nan() || spacing <= 0.0 {
        return Vec::new();
    }
    let rings: Arc<[Vec<Pt>]> = rings.into();
    let mut out = Vec::new();
    for &angle in angles {
        let d = (angle.cos(), angle.sin());
        let n = (-d.1, d.0);
        let range = |v: Pt| {
            all.iter()
                .map(|p| p.0 * v.0 + p.1 * v.1)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                    (lo.min(x), hi.max(x))
                })
        };
        let (along_lo, along_hi) = range(d);
        let (across_lo, across_hi) = range(n);
        let mut k = (across_lo / spacing).ceil();
        while k * spacing <= across_hi {
            if !budget.take() {
                return out;
            }
            let o = k * spacing;
            let at = |s: f64| (n.0 * o + d.0 * s, n.1 * o + d.1 * s);
            out.push(Shape::Clipped {
                rings: rings.clone(),
                inner: Box::new(stroke(vec![at(along_lo), at(along_hi)], false, width)),
            });
            k += 1.0;
        }
    }
    out
}

/// Font size, width and digit height of `text` set so its digits are `height` tall (Arimo regular).
pub(super) fn number_metrics(text: &str, height: f64, bold: bool) -> (f64, f64, f64) {
    let face = fonts::face(bold, false);
    let size = height / fonts::cap_height(face);
    (size, fonts::text_width(text, face) * size, height)
}

/// A control number with its digits `height` tall, centred on `centre`; with `stroke` its outline of that width.
pub(super) fn number(
    text: &str,
    centre: Pt,
    height: f64,
    bold: bool,
    stroke: Option<f64>,
) -> Shape {
    let (size, w, h) = number_metrics(text, height, bold);
    Shape::Text {
        origin: (centre.0 - w / 2.0, centre.1 + h / 2.0),
        size,
        bold,
        italic: false,
        text: text.to_string(),
        rotation: 0.0,
        stroke,
    }
}

/// `text` in Arimo of font size `size`, one shape per line, its first line's top at `top_left`.
pub(super) fn text_lines(text: &str, top_left: Pt, size: f64) -> Vec<Shape> {
    styled_lines(text, top_left, size, false, false)
}

/// [`text_lines`] in the bold or italic face.
pub(super) fn styled_lines(
    text: &str,
    top_left: Pt,
    size: f64,
    bold: bool,
    italic: bool,
) -> Vec<Shape> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| Shape::Text {
            origin: (
                top_left.0,
                top_left.1 + (fonts::ASCENT + i as f64 * fonts::LINE_SPACING) * size,
            ),
            size,
            bold,
            italic,
            text: l.to_string(),
            rotation: 0.0,
            stroke: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_across_east_join_and_whole_gaps_drop_the_circle() {
        assert_eq!(kept_arcs(&[]), [(0.0, 360.0)]);
        assert_eq!(kept_arcs(&[(-30.0, 30.0)]), [(30.0, 330.0)]);
        assert_eq!(kept_arcs(&[(10.0, 20.0)]), [(20.0, 370.0)]);
        assert_eq!(kept_arcs(&[(0.0, 360.0)]), []);
        assert_eq!(
            kept_arcs(&[(100.0, 120.0), (110.0, 130.0), (200.0, 210.0)]),
            [(210.0, 460.0), (130.0, 200.0)]
        );
    }

    #[test]
    fn gaps_cut_a_line_and_dashes_follow_it() {
        assert_eq!(
            without(3.0, 97.0, &[(20.0, 30.0)]),
            [(3.0, 20.0), (30.0, 97.0)]
        );
        assert_eq!(
            without(3.0, 97.0, &[(0.0, 5.0), (90.0, 120.0)]),
            [(5.0, 90.0)]
        );
        assert!(without(3.0, 97.0, &[(0.0, 100.0)]).is_empty());
        let mut budget = Budget::new(5);
        let d = dashes(&[(0.0, 0.0), (30.0, 0.0)], 2.0, 0.5, 0.35, &mut budget);
        assert_eq!(d.len(), 5);
        assert!(budget.cut);
    }

    #[test]
    fn hatch_covers_the_box_and_respects_the_budget() {
        let square = vec![vec![(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)]];
        let mut budget = Budget::new(1000);
        let vertical = hatch(square.clone(), &[PI / 2.0], 0.6, 0.25, &mut budget);
        assert_eq!(vertical.len(), 11);
        let mut budget = Budget::new(3);
        assert_eq!(hatch(square, &[PI / 2.0], 0.6, 0.25, &mut budget).len(), 3);
        assert!(budget.cut);
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn path(shape: &Shape) -> &[Pt] {
        match shape {
            Shape::Stroke { path, .. } => path,
            other => panic!("not a stroke: {other:?}"),
        }
    }

    #[test]
    fn the_direction_of_two_equal_points_is_none() {
        assert_eq!(direction((1.0, 1.0), (1.0, 1.0)), None);
        // Page frame: +y is down, so a point below is a quarter turn.
        assert!(near(direction((0.0, 0.0), (0.0, 2.0)).unwrap(), PI / 2.0));
        assert!(near(direction((0.0, 0.0), (-1.0, 0.0)).unwrap(), PI));
    }

    #[test]
    fn a_path_is_measured_through_its_bends() {
        assert_eq!(length(&[]), 0.0);
        assert_eq!(length(&[(1.0, 1.0)]), 0.0);
        assert!(near(length(&[(0.0, 0.0), (3.0, 0.0), (3.0, 4.0)]), 7.0));
    }

    #[test]
    fn the_exit_from_a_circle_skips_bends_inside_it() {
        // Straight out: the path leaves at the radius.
        assert!(near(exit_length(&[(0.0, 0.0), (10.0, 0.0)], 3.0), 3.0));
        // The first bend lies inside the circle: the path is longer than the radius when it leaves.
        let bent = [(0.0, 0.0), (0.0, 2.0), (10.0, 2.0)];
        let exit = exit_length(&bent, 3.0);
        assert!(
            near(exit, 2.0 + (9.0f64 - 4.0).sqrt() - 0.0 - 0.0),
            "{exit}"
        );
        // A path that stays inside the circle never leaves it: its whole length.
        assert!(near(exit_length(&[(0.0, 0.0), (1.0, 0.0)], 3.0), 1.0));
        // No radius, no path.
        assert_eq!(exit_length(&[(0.0, 0.0), (5.0, 0.0)], 0.0), 0.0);
        assert_eq!(exit_length(&[], 3.0), 0.0);
    }

    #[test]
    fn pieces_keep_the_bends_between_their_ends() {
        let l = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let whole = pieces(&l, 2.0, 18.0, &[]);
        assert_eq!(whole, [vec![(2.0, 0.0), (10.0, 0.0), (10.0, 8.0)]]);
        // A gap across the bend leaves one piece on each side and drops the bend.
        let cut = pieces(&l, 2.0, 18.0, &[(9.0, 12.0)]);
        assert_eq!(
            cut,
            [vec![(2.0, 0.0), (9.0, 0.0)], vec![(10.0, 2.0), (10.0, 8.0)]]
        );
        // Unsorted and non-finite gaps do not disturb the result.
        let odd = pieces(
            &l,
            0.0,
            20.0,
            &[(15.0, 16.0), (f64::NAN, 3.0), (5.0, 6.0), (7.0, 7.0)],
        );
        assert_eq!(odd.len(), 3);
    }

    #[test]
    fn dashes_start_with_a_dash_and_ignore_a_useless_pattern() {
        let mut budget = Budget::new(100);
        let line_ = [(0.0, 0.0), (10.0, 0.0)];
        let d = dashes(&line_, 2.0, 1.0, 0.3, &mut budget);
        // Dashes at 0, 3, 6 and 9; the last is cut at the end of the line.
        assert_eq!(d.len(), 4);
        assert_eq!(path(&d[0]), [(0.0, 0.0), (2.0, 0.0)]);
        assert_eq!(path(&d[3]), [(9.0, 0.0), (10.0, 0.0)]);
        assert!(!budget.cut);
        for (dash, gap) in [
            (0.0, 1.0),
            (-1.0, 3.0),
            (f64::NAN, 1.0),
            (2.0, f64::NAN),
            (1.0, -1.0),
        ] {
            assert!(
                dashes(&line_, dash, gap, 0.3, &mut budget).is_empty(),
                "{dash} {gap}"
            );
        }
        // No gap at all is a solid line of dashes end to end.
        assert_eq!(dashes(&line_, 5.0, 0.0, 0.3, &mut budget).len(), 2);
    }

    #[test]
    fn crosses_are_spread_evenly_and_a_short_path_gets_one() {
        let mut budget = Budget::new(100);
        let l = [(0.0, 0.0), (30.0, 0.0)];
        let c = crosses_along(&l, 3.0, 5.0, 0.3, &mut budget);
        // Six equal parts, a cross (two strokes) in the middle of each, the first at 2.5.
        assert_eq!(c.len(), 12);
        let mid = |i: usize| {
            let p = path(&c[i]);
            ((p[0].0 + p[1].0) / 2.0, (p[0].1 + p[1].1) / 2.0)
        };
        assert!(near(mid(0).0, 2.5) && near(mid(10).0, 27.5));
        // A path shorter than the spacing still gets its one cross, in the middle.
        let short = crosses_along(&[(0.0, 0.0), (1.0, 0.0)], 3.0, 5.0, 0.3, &mut budget);
        assert_eq!(short.len(), 2);
        // A budget of three crosses two and a half: the third stroke pair is cut.
        let mut small = Budget::new(2);
        assert_eq!(crosses_along(&l, 3.0, 5.0, 0.3, &mut small).len(), 4);
        assert!(small.cut);
    }

    #[test]
    fn a_cross_is_two_strokes_at_45_degrees_to_the_given_angle() {
        let [a, b] = cross((5.0, 5.0), 2.0, 0.0, 0.3);
        // Arms of length 2 through the centre, at +45 and -45 degrees.
        let r = 2.0f64.sqrt() / 2.0;
        assert!(near(path(&a)[0].0, 5.0 + r) && near(path(&a)[0].1, 5.0 + r));
        assert!(near(path(&a)[1].0, 5.0 - r));
        assert!(near(path(&b)[0].0, 5.0 + r) && near(path(&b)[0].1, 5.0 - r));
    }

    #[test]
    fn a_circle_without_gaps_is_one_closed_stroke_and_with_gaps_one_arc_per_piece() {
        let whole = circle((10.0, 10.0), 3.0, 0.4, &[]);
        assert_eq!(whole.len(), 1);
        assert!(matches!(whole[0], Shape::Stroke { closed: true, .. }));
        assert_eq!(path(&whole[0]).len(), CIRCLE_SEGMENTS);
        assert!(
            path(&whole[0])
                .iter()
                .all(|p| near(dist(*p, (10.0, 10.0)), 3.0))
        );
        // Two gaps leave two arcs, each starting and ending on the circle.
        let arcs = circle((10.0, 10.0), 3.0, 0.4, &[(0.0, 30.0), (180.0, 210.0)]);
        assert_eq!(arcs.len(), 2);
        for a in &arcs {
            assert!(matches!(a, Shape::Stroke { closed: false, .. }));
            assert!(path(a).iter().all(|p| near(dist(*p, (10.0, 10.0)), 3.0)));
        }
        // The first arc runs from 30 to 180 degrees.
        let p = path(&arcs[0]);
        assert!(near(p[0].0, 10.0 + 3.0 * 30f64.to_radians().cos()));
        assert!(near(p.last().unwrap().0, 7.0));
        // A gap of the whole circle leaves nothing.
        assert!(circle((0.0, 0.0), 3.0, 0.4, &[(0.0, 360.0)]).is_empty());
    }

    #[test]
    fn a_triangle_has_its_corner_towards_the_given_direction() {
        let t = triangle((1.0, 1.0), 6.0, 0.0, 0.4);
        let p = path(&t);
        assert_eq!(p.len(), 3);
        assert!(matches!(t, Shape::Stroke { closed: true, .. }));
        let r = triangle_radius(6.0);
        assert!(near(p[0].0, 1.0 + r) && near(p[0].1, 1.0));
        // Equal sides of the given length.
        assert!(near(dist(p[0], p[1]), 6.0) && near(dist(p[1], p[2]), 6.0));
    }

    #[test]
    fn a_hatch_of_nothing_or_with_a_useless_spacing_is_empty() {
        let mut budget = Budget::new(10);
        assert!(hatch(Vec::new(), &[0.0], 1.0, 0.2, &mut budget).is_empty());
        assert!(hatch(vec![Vec::new()], &[0.0], 1.0, 0.2, &mut budget).is_empty());
        let ring = vec![vec![(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)]];
        for spacing in [0.0, -1.0, f64::NAN] {
            assert!(hatch(ring.clone(), &[0.0], spacing, 0.2, &mut budget).is_empty());
        }
        assert!(!budget.cut);
    }

    #[test]
    fn a_control_number_is_centred_on_its_point() {
        let Shape::Text {
            origin, size, text, ..
        } = number("12", (10.0, 20.0), 4.0, false, None)
        else {
            panic!("text")
        };
        let (_, w, h) = number_metrics("12", 4.0, false);
        assert_eq!(text, "12");
        assert!(near(origin.0, 10.0 - w / 2.0));
        // The baseline lies half the digit height below the centre.
        assert!(near(origin.1, 20.0 + h / 2.0));
        assert!(
            size > 4.0,
            "the font size is larger than the digit height: {size}"
        );
    }

    #[test]
    fn text_lines_leave_out_blank_lines_but_keep_their_height() {
        let l = text_lines("one\n  \ntwo", (5.0, 10.0), 2.0);
        assert_eq!(l.len(), 2);
        let y = |s: &Shape| match s {
            Shape::Text { origin, .. } => origin.1,
            _ => panic!("text"),
        };
        // `two` is the third line: two line spacings below `one`.
        assert!(near(y(&l[1]) - y(&l[0]), 2.0 * fonts::LINE_SPACING * 2.0));
        assert!(near(y(&l[0]), 10.0 + fonts::ASCENT * 2.0));
        assert!(text_lines("", (0.0, 0.0), 2.0).is_empty());
    }

    #[test]
    fn a_cup_no_wider_than_its_line_collapses_to_the_centre_without_nan() {
        for (size, width) in [(0.4, 0.4), (0.3, 0.4), (0.0, 0.0)] {
            for shape in water((10.0, 10.0), size, width) {
                assert!(
                    path(&shape)
                        .iter()
                        .all(|p| p.0.is_finite() && p.1.is_finite())
                );
            }
        }
    }

    #[test]
    fn the_cup_is_as_wide_as_its_size_less_the_line_between_the_line_centres() {
        let cup = water((10.0, 10.0), 4.0, 0.4);
        let inner = 3.6;
        // The two sides run from x = ±1340 to ±820 of OOM's 2680 µm wide cup.
        let (left, right) = (path(&cup[0]), path(&cup[1]));
        assert!(near(left[0].0, 10.0 - inner / 2.0), "{left:?}");
        assert!(near(left[1].0, 10.0 - 820.0 / 2680.0 * inner), "{left:?}");
        assert!(near(right[0].0, 10.0 + inner / 2.0), "{right:?}");
        assert!(near(right[1].0, 10.0 + 820.0 / 2680.0 * inner), "{right:?}");
    }

    #[test]
    fn the_symbols_of_points_are_drawn_around_their_centre() {
        let aid = first_aid((10.0, 10.0), 4.0, 1.0);
        assert_eq!(aid.len(), 2);
        assert_eq!(path(&aid[0]), [(8.0, 10.0), (12.0, 10.0)]);
        assert_eq!(path(&aid[1]), [(10.0, 8.0), (10.0, 12.0)]);
        // The cup stays within its outside measure.
        let cup = water((10.0, 10.0), 4.0, 0.4);
        assert_eq!(cup.len(), 4);
        for shape in &cup {
            for p in path(shape) {
                assert!(
                    (p.0 - 10.0).abs() <= 2.0 && (p.1 - 10.0).abs() <= 2.0,
                    "{p:?}"
                );
            }
        }
        // A crossing point has two lines on either side of the way through.
        let x = crossing_point((0.0, 0.0), 3.0, 0.0, 0.3);
        assert_eq!(x.len(), 2);
        let ys: Vec<f64> = x.iter().map(|s| path(s)[0].1).collect();
        assert!(ys[0] > 0.0 && ys[1] < 0.0 && near(ys[0], -ys[1]));
    }
}
