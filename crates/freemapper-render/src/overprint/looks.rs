// SPDX-License-Identifier: AGPL-3.0-or-later

//! Special objects with the look their course file gives them, as Purple Pen draws them (`CourseObject.cs`,
//! `CourseLayout.cs`; core ADR 0063).

use super::CourseLook;
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::Arc;

use freemapper_course::{
    LineAppearance, LineKind, Special, SpecialColor, SpecialStyles, TextStyle,
};
use freemapper_omap::MapCoord;

use super::{Scaled, applies, symbols};
use crate::fonts;
use crate::page::{
    DirectColour, FillRule, Overprint, PaperBox, Pt, RasterImage, Shape, SheetItem, TintedShape,
};

/// Line of a registration mark and border of a temporary construction, in mm at the base scale.
const THIN_LINE_MM: f64 = 0.1;
/// Width and height of a registration mark, in mm at the base scale.
const REGISTRATION_MARK_MM: f64 = 4.0;
/// Longest stretch of an optional crossing point, in mm at the base scale: more than any sheet is wide.
const MAX_STRETCH_MM: f64 = 1000.0;
/// Share of the course colour that fills a temporary construction.
const CONSTRUCTION_TINT: f64 = 0.5;

/// What the special objects of an event look like: the styles of the reader and the decoded images, both keyed
/// by the index in `FittedEvent::specials`. An image without an entry is not drawn.
#[derive(Debug, Clone, Copy)]
pub struct SpecialLooks<'a> {
    pub styles: &'a SpecialStyles,
    pub images: &'a BTreeMap<usize, Arc<RasterImage>>,
}

/// The items of the objects in their own colours, collected in Purple Pen's paint order: images, then own
/// colours, then black.
#[derive(Default)]
pub(super) struct OwnItems {
    images: Vec<SheetItem>,
    coloured: Vec<SheetItem>,
    black: Vec<SheetItem>,
}

impl OwnItems {
    pub(super) fn in_paint_order(self) -> Vec<SheetItem> {
        let mut all = self.images;
        all.extend(self.coloured);
        all.extend(self.black);
        all
    }

    /// Puts `shapes` where `colour` belongs: a purple into its layer of `o`, any other colour here.
    fn paint(&mut self, colour: SpecialColor, shapes: Vec<Shape>, o: &mut Overprint) {
        let item = |colour| move |shape| SheetItem::Shape { colour, shape };
        match colour {
            SpecialColor::Purple => o.upper.extend(shapes),
            SpecialColor::LowerPurple => o.lower.extend(shapes),
            SpecialColor::Black => self
                .black
                .extend(shapes.into_iter().map(item(DirectColour::BLACK))),
            SpecialColor::Cmyk { c, m, y, k } => {
                let cmyk = [c, m, y, k].map(|v| v.clamp(0.0, 1.0));
                self.coloured
                    .extend(shapes.into_iter().map(item(DirectColour { cmyk })));
            }
        }
    }
}

/// The page a special object is drawn on.
pub(super) struct Sheet<'a, F> {
    /// The name special objects know the course by (`Course::filter_name`).
    pub course: &'a str,
    pub to_page: &'a F,
    pub sizes: &'a Scaled,
    pub course_factor: f64,
    pub geometry: f64,
    pub look: &'a CourseLook,
}

/// Draws the special object number `index` with its look. `false` when its look adds nothing to the plain
/// drawing, which the caller then does.
pub(super) fn draw<F: Fn(MapCoord) -> Pt>(
    (index, special): (usize, &Special<MapCoord>),
    looks: SpecialLooks<'_>,
    sheet: &Sheet<'_, F>,
    budget: &mut symbols::Budget,
    own: &mut OwnItems,
    o: &mut Overprint,
) -> bool {
    let here = applies(special.courses(), sheet.course);
    let page = |c: &MapCoord| (sheet.to_page)(*c);
    let f = sheet.course_factor;
    let mut line = |path: Outline, o: &mut Overprint| {
        let look = looks.styles.lines.get(&index).copied().unwrap_or_default();
        let shapes = path.stroked(&look, sheet.geometry, budget);
        own.paint(look.color, shapes, o);
    };
    match special {
        _ if !here => {}
        Special::Line { path, .. } => {
            if path.len() > 1 {
                line(Outline::Open(path.iter().map(page).collect()), o);
            }
        }
        Special::Rectangle {
            from,
            to,
            corner_radius_mm,
            ..
        } => {
            let radius = corner_radius_mm * sheet.geometry;
            line(Outline::Box(page(from), page(to), radius), o);
        }
        Special::Ellipse { from, to, .. } => line(Outline::Ellipse(page(from), page(to)), o),
        Special::Text {
            pt, text, size_mm, ..
        } => {
            let plain = TextStyle::default();
            let look = looks.styles.texts.get(&index).unwrap_or(&plain);
            let size = font_size(text, *size_mm, look) * sheet.geometry;
            if size.is_finite() && size > 0.0 {
                let shapes = symbols::styled_lines(text, page(pt), size, look.bold, look.italic);
                own.paint(look.color.unwrap_or(SpecialColor::Purple), shapes, o);
            }
        }
        Special::RegistrationMark { pt, .. } => o.upper.extend(symbols::upright_cross(
            page(pt),
            REGISTRATION_MARK_MM * sheet.look.circle_ratio * f,
            THIN_LINE_MM * sheet.look.line_ratio * f,
        )),
        Special::OptionalCrossing {
            pt,
            orientation_deg,
            stretch,
            ..
        } => {
            // Purple Pen's sign stands upright at 0 degrees and turns counter-clockwise on paper.
            let along = -PI / 2.0 - orientation_deg.to_radians();
            let stretch = stretch
                .filter(|s| !s.is_nan())
                .unwrap_or(0.0)
                .clamp(0.0, MAX_STRETCH_MM)
                * f;
            o.lower.extend(symbols::stretched_crossing_point(
                page(pt),
                sheet.sizes.crossing,
                along,
                stretch,
                sheet.sizes.line,
            ));
        }
        Special::TemporaryConstruction { rings, .. } => {
            let rings: Vec<Vec<Pt>> = rings
                .iter()
                .filter(|r| r.len() >= 3)
                .map(|r| r.iter().map(page).collect())
                .collect();
            if !rings.is_empty() {
                o.upper.extend(
                    rings
                        .iter()
                        .map(|r| symbols::ring(r.clone(), THIN_LINE_MM * f)),
                );
                o.tinted.push(TintedShape {
                    share: CONSTRUCTION_TINT,
                    shape: Shape::Fill {
                        rings,
                        rule: FillRule::EvenOdd,
                    },
                });
            }
        }
        Special::Image { from, to, .. } => {
            if let Some(image) = looks.images.get(&index) {
                let (a, b) = (page(from), page(to));
                own.images.push(SheetItem::Image {
                    rect: PaperBox {
                        min: (a.0.min(b.0), a.1.min(b.1)),
                        max: (a.0.max(b.0), a.1.max(b.1)),
                    },
                    image: image.clone(),
                });
            }
        }
        _ => return false,
    }
    true
}

/// The font size of `text` in map mm. Purple Pen gives the height of a digit, or fits the text into its box.
fn font_size(text: &str, size_mm: f64, look: &TextStyle) -> f64 {
    let face = fonts::face(look.bold, look.italic);
    if !look.auto_size {
        return size_mm / fonts::cap_height(face);
    }
    let (width, height) = look.box_mm.unwrap_or((f64::INFINITY, size_mm));
    let widest = text
        .lines()
        .map(|l| fonts::text_width(l, face))
        .fold(0.0, f64::max);
    let by_height = height / (text.lines().count().max(1) as f64 * fonts::LINE_SPACING);
    if widest > 0.0 && width > 0.0 {
        by_height.min(width / widest)
    } else {
        by_height
    }
}

/// The course of a line special object.
enum Outline {
    Open(Vec<Pt>),
    /// Two opposite corners and the corner radius.
    Box(Pt, Pt, f64),
    Ellipse(Pt, Pt),
}

impl Outline {
    /// The path moved sideways by `by`: to the left of an open line, outwards from a closed one.
    fn moved(&self, by: f64) -> Vec<Pt> {
        let grown = |a: Pt, b: Pt| {
            let (x0, x1) = (a.0.min(b.0) - by, a.0.max(b.0) + by);
            let (y0, y1) = (a.1.min(b.1) - by, a.1.max(b.1) + by);
            ((x0, y0), (x1.max(x0), y1.max(y0)))
        };
        match self {
            Outline::Open(path) => symbols::parallel(path, by),
            Outline::Box(a, b, radius) => {
                let radius = if *radius > 0.0 { radius + by } else { 0.0 };
                let (a, b) = grown(*a, *b);
                symbols::rounded_box(a, b, radius)
            }
            Outline::Ellipse(a, b) => {
                let (a, b) = grown(*a, *b);
                symbols::ellipse_path(a, b)
            }
        }
    }

    /// The strokes of the line as `look` says, its lengths times `scale`.
    fn stroked(
        &self,
        look: &LineAppearance,
        scale: f64,
        budget: &mut symbols::Budget,
    ) -> Vec<Shape> {
        let open = matches!(self, Outline::Open(_));
        let width = look.width_mm * scale;
        let whole = |path: Vec<Pt>| {
            if open {
                symbols::line(path, width)
            } else {
                symbols::ring(path, width)
            }
        };
        let gap = look.gap_mm.unwrap_or(0.0).max(0.0) * scale;
        let dash = look.dash_mm.unwrap_or(0.0) * scale;
        match look.kind {
            LineKind::Double => {
                let by = (gap + width) / 2.0;
                vec![whole(self.moved(by)), whole(self.moved(-by))]
            }
            LineKind::Dashed if dash > 0.0 && gap > 0.0 => {
                let mut path = self.moved(0.0);
                if !open {
                    path.extend(path.first().copied());
                }
                symbols::dashes(&path, dash, gap, width, budget)
            }
            LineKind::Single | LineKind::Dashed => vec![whole(self.moved(0.0))],
        }
    }
}

#[cfg(test)]
mod tests;
