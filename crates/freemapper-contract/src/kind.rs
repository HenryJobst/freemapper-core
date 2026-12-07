// SPDX-License-Identifier: AGPL-3.0-or-later

//! The map kinds of the suite and the scales freemapper draws them at.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The largest factor [`MapKind::symbol_enlargement`] returns; a symbol larger than this hides the map.
pub const MAX_SYMBOL_ENLARGEMENT: f64 = 4.0;

/// Kartenart: the kind of map, as freemapper's glossary defines it. The one definition for the suite: the
/// name is what `map_kind` in `freemapper.toml`, the command lines and the rule profiles say.
///
/// A name this version does not know is not a kind; see [`crate::SidecarKind::Unknown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapKind {
    Sprint,
    Schoolyard,
    Forest,
}

impl MapKind {
    /// Every map kind, in the order rule profiles list them.
    pub const ALL: [MapKind; 3] = [MapKind::Sprint, MapKind::Schoolyard, MapKind::Forest];

    /// The lower-case name, as files and command lines write it.
    pub fn name(self) -> &'static str {
        match self {
            MapKind::Sprint => "sprint",
            MapKind::Schoolyard => "schoolyard",
            MapKind::Forest => "forest",
        }
    }

    /// The kind with this name; the comparison is exact, so `Sprint` is no kind.
    pub fn from_name(name: &str) -> Option<MapKind> {
        MapKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The scale (denominator) the standard draws this kind of map at: symbols at 100 %.
    pub fn base_scale(self) -> u32 {
        match self {
            MapKind::Sprint => 4000,
            MapKind::Schoolyard => 1000,
            MapKind::Forest => 15000,
        }
    }

    /// The usual map scales of this kind, ascending: the ones a UI suggests without asking. Empty for a kind
    /// freemapper does not write. Any other scale inside [`MapKind::scale_range`] is unusual but valid.
    /// Print scales are another matter: a sprint map drawn at 1:4000 is printed at 1:3000 by enlarging it.
    pub fn drawing_scales(self) -> &'static [u32] {
        match self {
            MapKind::Sprint => &[3000, 4000, 5000],
            MapKind::Schoolyard => &[1000],
            // ISOM 2017-2: 1:15000, and 1:10000 and 1:7500 with the symbols at 150 % and 200 %.
            MapKind::Forest => &[7500, 10000, 15000],
        }
    }

    /// The scales (denominators) a map of this kind may be drawn at, ends included.
    pub fn scale_range(self) -> std::ops::RangeInclusive<u32> {
        match self {
            MapKind::Sprint => 500..=8000,
            MapKind::Schoolyard => 1000..=1000,
            MapKind::Forest => 5000..=25000,
        }
    }

    /// Whether `scale` is one of the [usual scales](MapKind::drawing_scales) of this kind.
    pub fn is_usual_scale(self, scale: u32) -> bool {
        self.drawing_scales().contains(&scale)
    }

    /// The factor the standard enlarges symbols by when a map of this kind is drawn at `scale`:
    /// `base_scale / scale`, at least 1.0 (a smaller scale keeps the base size) and at most
    /// [`MAX_SYMBOL_ENLARGEMENT`]. A schoolyard map is not enlarged here.
    pub fn symbol_enlargement(self, scale: u32) -> f64 {
        if self == MapKind::Schoolyard || scale == 0 {
            return 1.0;
        }
        (f64::from(self.base_scale()) / f64::from(scale)).clamp(1.0, MAX_SYMBOL_ENLARGEMENT)
    }

    /// Whether freemapper writes maps of this kind.
    pub fn is_written_by_freemapper(self) -> bool {
        !self.drawing_scales().is_empty()
    }
}

impl fmt::Display for MapKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The name is no map kind of this version.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown map kind `{0}`")]
pub struct UnknownKind(pub String);

impl FromStr for MapKind {
    type Err = UnknownKind;

    fn from_str(name: &str) -> Result<MapKind, UnknownKind> {
        MapKind::from_name(name).ok_or_else(|| UnknownKind(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_are_exact() {
        for kind in MapKind::ALL {
            assert_eq!(MapKind::from_name(kind.name()), Some(kind));
            assert_eq!(kind.name().parse::<MapKind>(), Ok(kind));
            assert_eq!(kind.to_string(), kind.name());
        }
        assert_eq!(MapKind::from_name("Sprint"), None);
        assert_eq!(MapKind::from_name("gym"), None);
        assert_eq!(
            "gym".parse::<MapKind>().unwrap_err().to_string(),
            "unknown map kind `gym`"
        );
    }

    #[test]
    fn serde_writes_the_name() {
        #[derive(Serialize, Deserialize)]
        struct File {
            map_kind: MapKind,
        }
        for kind in MapKind::ALL {
            let text = toml::to_string(&File { map_kind: kind }).unwrap();
            assert_eq!(text, format!("map_kind = \"{}\"\n", kind.name()));
            assert_eq!(toml::from_str::<File>(&text).unwrap().map_kind, kind);
        }
        assert!(toml::from_str::<File>("map_kind = \"gym\"\n").is_err());
    }

    #[test]
    fn the_base_scale_is_a_drawing_scale_of_every_kind_freemapper_writes() {
        for kind in MapKind::ALL {
            let scales = kind.drawing_scales();
            assert!(scales.is_sorted(), "{kind}");
            assert_eq!(
                kind.is_written_by_freemapper(),
                scales.contains(&kind.base_scale()),
                "{kind}"
            );
        }
        assert!(MapKind::Forest.is_written_by_freemapper());
        assert_eq!(MapKind::Forest.drawing_scales(), [7500, 10000, 15000]);
    }

    #[test]
    fn scale_range_contains_the_usual_scales_of_every_kind() {
        for kind in MapKind::ALL {
            let range = kind.scale_range();
            for scale in kind.drawing_scales() {
                assert!(range.contains(scale), "{kind} {scale}");
                assert!(kind.is_usual_scale(*scale), "{kind} {scale}");
            }
        }
        assert_eq!(MapKind::Sprint.scale_range(), 500..=8000);
        assert_eq!(MapKind::Forest.scale_range(), 5000..=25000);
        assert_eq!(MapKind::Schoolyard.scale_range(), 1000..=1000);
        assert!(!MapKind::Sprint.is_usual_scale(2000));
        assert_eq!(MapKind::Sprint.drawing_scales(), [3000, 4000, 5000]);
    }

    #[test]
    fn symbol_enlargement_follows_the_standard_table() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(MapKind::Sprint.symbol_enlargement(3000), 4.0 / 3.0));
        assert_eq!(MapKind::Sprint.symbol_enlargement(4000), 1.0);
        assert_eq!(MapKind::Sprint.symbol_enlargement(5000), 1.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(5000), 3.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(7500), 2.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(10000), 1.5);
        assert_eq!(MapKind::Forest.symbol_enlargement(15000), 1.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(20000), 1.0);
        assert_eq!(MapKind::Schoolyard.symbol_enlargement(1000), 1.0);
    }

    #[test]
    fn symbol_enlargement_is_capped() {
        assert_eq!(
            MapKind::Sprint.symbol_enlargement(500),
            MAX_SYMBOL_ENLARGEMENT
        );
        assert_eq!(MapKind::Sprint.symbol_enlargement(1000), 4.0);
        assert_eq!(MAX_SYMBOL_ENLARGEMENT, 4.0);
    }

    /// The OCAD reader of freemapper-omap enlarges ISSprOM by its own copy of the sprint formula, since
    /// that crate cannot depend on this one; both must give the same factor at every scale.
    #[cfg(feature = "check")]
    #[test]
    fn the_ocad_reader_enlarges_sprint_symbols_by_this_formula() {
        for scale in 0..=10_000 {
            assert_eq!(
                freemapper_omap::symbol_set::issprom_enlargement(scale),
                MapKind::Sprint.symbol_enlargement(scale),
                "1:{scale}"
            );
        }
    }
}
