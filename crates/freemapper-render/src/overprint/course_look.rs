// SPDX-License-Identifier: AGPL-3.0-or-later

//! The look a course file gives its courses beyond the symbol sizes, as Purple Pen applies it (`CourseObject.cs`;
//! core ADR 0064).

#[cfg(test)]
mod tests;

/// What the appearance settings of a course file change that [`super::CourseSymbolSizes`] cannot say. The default
/// changes nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct CourseLook {
    /// Factor on the point symbols of fixed size: the bar of a map issue point, the crosses of a forbidden
    /// route with their lines and the registration mark. The caller applies the same factor to the point symbols in its `CourseSymbolSizes`.
    pub circle_ratio: f64,
    /// Factor on the lines of the registration mark. The caller applies the same factor to the lines in its
    /// `CourseSymbolSizes`.
    pub line_ratio: f64,
    /// Control numbers in the bold face.
    pub number_bold: bool,
    /// Width of the white outline on each side of a control number, in mm at the base scale; 0 for none.
    pub number_outline_mm: f64,
    /// Diameter of the dot in the centre of a control circle, in mm at the base scale; 0 for none.
    pub center_dot_mm: f64,
}

impl Default for CourseLook {
    fn default() -> Self {
        CourseLook {
            circle_ratio: 1.0,
            line_ratio: 1.0,
            number_bold: false,
            number_outline_mm: 0.0,
            center_dot_mm: 0.0,
        }
    }
}
