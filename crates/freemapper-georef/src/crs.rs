// SPDX-License-Identifier: AGPL-3.0-or-later

//! Coordinate reference systems: ETRS89 / UTM zones 28N through 36N (EPSG:25828 to EPSG:25836),
//! NZTM2000 (EPSG:2193) and the Polish source grid PL-1992.
//!
// Provenance: freemapper `crates/freemapper/src/crs.rs` (freemapper v0.9.0, commit 0f25841), public items
// and tests unchanged. The Krüger series moved to [`crate::tm`], the one Transverse Mercator implementation;
// `Crs` projects through it.

/// Geographic position in degrees (ETRS89, treated as identical to WGS84).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

/// Projected position (easting / northing) in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectedPoint {
    pub easting: f64,
    pub northing: f64,
}

/// Axis-parallel rectangle in projected coordinates (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub min_e: f64,
    pub min_n: f64,
    pub max_e: f64,
    pub max_n: f64,
}

impl BoundingBox {
    /// The box grown by `m` metres on every side.
    pub fn buffered(&self, m: f64) -> Self {
        Self {
            min_e: self.min_e - m,
            min_n: self.min_n - m,
            max_e: self.max_e + m,
            max_n: self.max_n + m,
        }
    }

    /// The smallest box with corners on multiples of `step` that contains this box.
    pub fn snapped_outward(&self, step: f64) -> Self {
        Self {
            min_e: (self.min_e / step).floor() * step,
            min_n: (self.min_n / step).floor() * step,
            max_e: (self.max_e / step).ceil() * step,
            max_n: (self.max_n / step).ceil() * step,
        }
    }

    /// The common part of both boxes, if it is not empty.
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let b = Self {
            min_e: self.min_e.max(other.min_e),
            min_n: self.min_n.max(other.min_n),
            max_e: self.max_e.min(other.max_e),
            max_n: self.max_n.min(other.max_n),
        };
        (b.min_e < b.max_e && b.min_n < b.max_n).then_some(b)
    }

    pub fn width(&self) -> f64 {
        self.max_e - self.min_e
    }

    pub fn height(&self) -> f64 {
        self.max_n - self.min_n
    }
}

/// EPSG code of ETRS89 / UTM zone 33N.
pub const EPSG_UTM33: u32 = 25833;

/// Central meridian of UTM zone 33 in degrees (zone 32: 9°).
use crate::tm::{GRS80, Projected, TransverseMercator};

/// A projected CRS freemapper works in: ETRS89 / UTM zones 28N through 36N, or NZTM2000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Crs {
    /// EPSG:25828, the Canary Islands. REGCAN95 / UTM zone 28N (EPSG:4083) is the same to well under
    /// 1 m.
    Utm28,
    /// EPSG:25829, western Scotland.
    Utm29,
    /// EPSG:25830, most of Great Britain.
    Utm30,
    /// EPSG:25831, eastern Great Britain.
    Utm31,
    /// EPSG:25832, Saxony-Anhalt, Hamburg, Thuringia, Hesse.
    Utm32,
    /// EPSG:25833, Brandenburg, Berlin, Saxony.
    Utm33,
    /// EPSG:25834, Poland east of about 18° E.
    Utm34,
    /// EPSG:25835, Finland (ETRS-TM35FIN, EPSG:3067, is the same projection).
    Utm35,
    /// EPSG:25836, eastern Finland and the north-east.
    Utm36,
    /// EPSG:2193, New Zealand Transverse Mercator (NZGD2000, treated as identical to WGS84).
    Nztm2000,
}

impl Crs {
    pub fn epsg(self) -> u32 {
        match self {
            Self::Utm28 => 25828,
            Self::Utm29 => 25829,
            Self::Utm30 => 25830,
            Self::Utm31 => 25831,
            Self::Utm32 => 25832,
            Self::Utm33 => EPSG_UTM33,
            Self::Utm34 => 25834,
            Self::Utm35 => 25835,
            Self::Utm36 => 25836,
            Self::Nztm2000 => 2193,
        }
    }

    pub fn from_epsg(epsg: u32) -> Option<Self> {
        match epsg {
            2193 => Some(Self::Nztm2000),
            25828 => Some(Self::Utm28),
            25829 => Some(Self::Utm29),
            25830 => Some(Self::Utm30),
            25831 => Some(Self::Utm31),
            25832 => Some(Self::Utm32),
            EPSG_UTM33 => Some(Self::Utm33),
            25834 => Some(Self::Utm34),
            25835 => Some(Self::Utm35),
            25836 => Some(Self::Utm36),
            _ => None,
        }
    }

    /// UTM zone number; `None` for a grid that is not UTM.
    pub fn utm_zone(self) -> Option<u8> {
        match self {
            Self::Utm28 => Some(28),
            Self::Utm29 => Some(29),
            Self::Utm30 => Some(30),
            Self::Utm31 => Some(31),
            Self::Utm32 => Some(32),
            Self::Utm33 => Some(33),
            Self::Utm34 => Some(34),
            Self::Utm35 => Some(35),
            Self::Utm36 => Some(36),
            Self::Nztm2000 => None,
        }
    }

    /// The UTM zone of the longitude, limited to zones 28 through 34. Zones 35 and 36 are never
    /// picked by position (a map there would change zone for the countries that end near 24° E);
    /// an adapter of Finland names its zone itself.
    pub fn for_position(p: LatLon) -> Self {
        if p.lon < -12.0 {
            Self::Utm28
        } else if p.lon < -6.0 {
            Self::Utm29
        } else if p.lon < 0.0 {
            Self::Utm30
        } else if p.lon < 6.0 {
            Self::Utm31
        } else if p.lon < 12.0 {
            Self::Utm32
        } else if p.lon < 18.0 {
            Self::Utm33
        } else {
            Self::Utm34
        }
    }

    /// The projection of this CRS, for callers that work with [`crate::tm`] directly.
    pub fn transverse_mercator(self) -> TransverseMercator {
        // `utm_zone` is `None` for NZTM2000 alone.
        match self.utm_zone() {
            Some(zone) => TransverseMercator::utm(zone, false, GRS80),
            None => TransverseMercator::nztm2000(),
        }
    }

    fn project(self, p: LatLon) -> Projected {
        self.transverse_mercator().project(p.lat, p.lon)
    }

    /// Projects a geographic position.
    pub fn forward(self, p: LatLon) -> ProjectedPoint {
        {
            let q = self.project(p);
            ProjectedPoint {
                easting: q.easting,
                northing: q.northing,
            }
        }
    }

    /// Geographic position of a projected point, by the inverse series of
    /// [`TransverseMercator::inverse`], so both directions agree to well below a millimetre. `None` for
    /// points no position projects to (far outside the zone), found by projecting the result forward again.
    pub fn inverse(self, p: ProjectedPoint) -> Option<LatLon> {
        let (lat, lon) = self.transverse_mercator().inverse(p.easting, p.northing);
        if !(lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0) {
            return None;
        }
        // Far outside the zone the series folds back onto the globe; a point that does not project to
        // where it came from is impossible.
        let back = self.forward(LatLon { lat, lon });
        ((back.easting - p.easting).abs() < 0.001 && (back.northing - p.northing).abs() < 0.001)
            .then_some(LatLon { lat, lon })
    }

    /// Grid convergence in degrees: angle from true north to grid north, negative west of the
    /// central meridian in the northern hemisphere and positive there in the southern (same sign
    /// convention as OOM).
    pub fn convergence_deg(self, p: LatLon) -> f64 {
        self.project(p).convergence_deg
    }

    /// Point scale factor of the projection at `p`.
    pub fn scale_factor(self, p: LatLon) -> f64 {
        self.project(p).scale_factor
    }

    /// `p`, given in `from`, in this CRS (through latitude/longitude).
    pub fn reproject(self, from: Crs, p: ProjectedPoint) -> Option<ProjectedPoint> {
        if from == self {
            return Some(p);
        }
        from.inverse(p).map(|q| self.forward(q))
    }
}

/// ETRS89 / Poland CS92 (EPSG:2180, PL-1992): a source grid of the Polish national data, not a
/// grid a project is made in. Transverse Mercator on GRS80, central meridian 19° E, scale 0.9993,
/// false easting 500 000 m, false northing -5 300 000 m.
pub struct Pl1992;

impl Pl1992 {
    fn projection() -> TransverseMercator {
        TransverseMercator {
            ellipsoid: GRS80,
            lat0: 0.0,
            lon0: 19.0,
            k0: 0.9993,
            false_easting: 500_000.0,
            false_northing: -5_300_000.0,
        }
    }

    /// Projects a geographic position to PL-1992.
    pub fn forward(p: LatLon) -> ProjectedPoint {
        let (easting, northing) = Self::projection().forward(p.lat, p.lon);
        ProjectedPoint { easting, northing }
    }
}

/// Projects a geographic position to EPSG:25833.
pub fn utm33_forward(p: LatLon) -> ProjectedPoint {
    Crs::Utm33.forward(p)
}

/// Geographic position of an EPSG:25833 point; see [`Crs::inverse`].
pub fn utm33_inverse(p: ProjectedPoint) -> Option<LatLon> {
    Crs::Utm33.inverse(p)
}

/// Grid convergence in EPSG:25833; see [`Crs::convergence_deg`].
pub fn grid_convergence_deg(p: LatLon) -> f64 {
    Crs::Utm33.convergence_deg(p)
}

/// Point scale factor in EPSG:25833.
pub fn point_scale_factor(p: LatLon) -> f64 {
    Crs::Utm33.scale_factor(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nztm2000_matches_proj() {
        for (lat, lon, e, n) in [
            (-41.2865, 174.7762, 1748735.5531, 5427916.4789),
            (-36.8485, 174.7633, 1757209.2535, 5920482.8089),
            (-45.8742, 170.5036, 1406262.1590, 4916899.0331),
            (-41.0, 173.0, 1_600_000.0, 5461242.9382),
        ] {
            let p = Crs::Nztm2000.forward(LatLon { lat, lon });
            assert!(
                (p.easting - e).abs() < 0.001 && (p.northing - n).abs() < 0.001,
                "{p:?}"
            );
            let back = Crs::Nztm2000.inverse(p).unwrap();
            assert!(
                (back.lat - lat).abs() < 1e-9 && (back.lon - lon).abs() < 1e-9,
                "{back:?}"
            );
        }
        assert_eq!(Crs::Nztm2000.epsg(), 2193);
        assert_eq!(Crs::from_epsg(2193), Some(Crs::Nztm2000));
        assert_eq!(Crs::from_epsg(2194), None);
        assert_eq!(Crs::Nztm2000.utm_zone(), None);
    }

    #[test]
    fn nztm2000_across_the_antimeridian() {
        let west = Crs::Nztm2000.forward(LatLon {
            lat: -43.9,
            lon: -176.5,
        });
        let east = Crs::Nztm2000.forward(LatLon {
            lat: -43.9,
            lon: 183.5,
        });
        assert!(
            (west.easting - east.easting).abs() < 0.001,
            "{west:?} {east:?}"
        );
        assert!(
            (west.northing - east.northing).abs() < 0.001,
            "{west:?} {east:?}"
        );
    }

    #[test]
    fn convergence_in_the_southern_hemisphere_follows_true_north() {
        for lon in [170.5, 175.5] {
            let p = LatLon { lat: -41.0, lon };
            let a = Crs::Nztm2000.forward(p);
            let b = Crs::Nztm2000.forward(LatLon {
                lat: p.lat + 1e-4,
                lon,
            });
            let true_north = (b.easting - a.easting)
                .atan2(b.northing - a.northing)
                .to_degrees();
            assert!((Crs::Nztm2000.convergence_deg(p) + true_north).abs() < 1e-4);
        }
    }

    #[test]
    fn utm33_inverse_reports_impossible_points() {
        for (easting, northing) in [(500_000.0, 1e9), (-5e7, 5_800_000.0), (f64::NAN, 0.0)] {
            assert_eq!(utm33_inverse(ProjectedPoint { easting, northing }), None);
        }
    }

    #[test]
    fn utm33_roundtrip() {
        for (lat, lon) in [(52.5388, 13.8433), (51.4, 11.9), (53.5, 14.7), (52.0, 15.0)] {
            let p = LatLon { lat, lon };
            let back = utm33_inverse(utm33_forward(p)).unwrap();
            let again = utm33_forward(back);
            let there = utm33_forward(p);
            assert!(
                (again.easting - there.easting).abs() < 0.001
                    && (again.northing - there.northing).abs() < 0.001,
                "{p:?} -> {back:?}"
            );
            assert!((back.lat - lat).abs() < 1e-8 && (back.lon - lon).abs() < 1e-8);
        }
    }

    #[test]
    fn bbox_buffer_snap_intersection() {
        let b = BoundingBox {
            min_e: 0.3,
            min_n: 0.3,
            max_e: 9.7,
            max_n: 9.7,
        };
        let buffered = b.buffered(1.0);
        assert!((buffered.min_e + 0.7).abs() < 1e-9 && (buffered.max_n - 10.7).abs() < 1e-9);
        assert_eq!(
            buffered.snapped_outward(1.0),
            BoundingBox {
                min_e: -1.0,
                min_n: -1.0,
                max_e: 11.0,
                max_n: 11.0
            }
        );
        assert!((b.width() - 9.4).abs() < 1e-9 && (b.height() - 9.4).abs() < 1e-9);
        let other = BoundingBox {
            min_e: 20.0,
            min_n: 0.0,
            max_e: 30.0,
            max_n: 10.0,
        };
        assert_eq!(b.intersection(&other), None);
        let overlap = BoundingBox {
            min_e: 5.0,
            ..other
        };
        assert_eq!(
            b.intersection(&overlap),
            Some(BoundingBox {
                min_e: 5.0,
                min_n: 0.3,
                max_e: 9.7,
                max_n: 9.7
            })
        );
    }

    /// (lat, lon, easting, northing, convergence_deg, scale factor), reference values from the
    /// Krüger series of order n^6.
    const REFERENCE: [(f64, f64, f64, f64, f64, f64); 3] = [
        (
            52.54024494927058,
            13.844335699781933,
            421622.9917,
            5821756.0323,
            -0.917390,
            0.99967540,
        ),
        (52.0, 15.0, 500000.0, 5761038.2125, 0.0, 0.99960000),
        (53.0, 12.0, 298694.2000, 5876481.1399, -2.396705, 1.00009740),
    ];

    #[test]
    fn zone32_round_trip_and_reference_points() {
        // Latina August Hermann Francke, Halle: 25833 E 289 795 N 5 707 067 is 25832 E 706 451
        // N 5 706 913 (reference rounded to metres).
        let p = Crs::Utm33
            .inverse(ProjectedPoint {
                easting: 289_795.0,
                northing: 5_707_067.0,
            })
            .unwrap();
        let q = Crs::Utm32.forward(p);
        assert!((q.easting - 706_451.0).abs() < 1.0, "{q:?}");
        assert!((q.northing - 5_706_913.0).abs() < 1.0, "{q:?}");
        let back = Crs::Utm32.inverse(q).unwrap();
        assert!((back.lat - p.lat).abs() < 1e-9 && (back.lon - p.lon).abs() < 1e-9);
        assert_eq!(Crs::Utm32.epsg(), 25832);
        assert_eq!(Crs::Utm33.epsg(), 25833);
        assert_eq!(Crs::from_epsg(25832), Some(Crs::Utm32));
        assert_eq!(Crs::from_epsg(4326), None);
        // The zone-33 wrappers are unchanged.
        assert_eq!(utm33_forward(p), Crs::Utm33.forward(p));
    }

    #[test]
    fn zone32_convergence_is_positive_east_of_its_meridian() {
        let halle = LatLon {
            lat: 51.48,
            lon: 11.97,
        };
        assert!((Crs::Utm32.convergence_deg(halle) - 2.33).abs() < 0.02);
        assert!((Crs::Utm33.convergence_deg(halle) + 2.37).abs() < 0.02);
        let on_meridian = LatLon {
            lat: 51.0,
            lon: 9.0,
        };
        assert!((Crs::Utm32.scale_factor(on_meridian) - 0.9996).abs() < 1e-9);
    }

    #[test]
    fn forward_reference_points() {
        for (lat, lon, e, n, _, _) in REFERENCE {
            let p = utm33_forward(LatLon { lat, lon });
            assert!(
                (p.easting - e).abs() < 0.001,
                "easting {} vs {e}",
                p.easting
            );
            assert!(
                (p.northing - n).abs() < 0.001,
                "northing {} vs {n}",
                p.northing
            );
        }
    }

    #[test]
    fn convergence_reference_points() {
        for (lat, lon, _, _, gamma, _) in REFERENCE {
            let g = grid_convergence_deg(LatLon { lat, lon });
            assert!((g - gamma).abs() < 1e-6, "convergence {g} vs {gamma}");
        }
    }

    #[test]
    fn scale_factor_reference_points() {
        for (lat, lon, _, _, _, k) in REFERENCE {
            let s = point_scale_factor(LatLon { lat, lon });
            assert!((s - k).abs() < 1e-8, "scale factor {s} vs {k}");
        }
    }

    // The reference values of the next tests come from an independent Redfearn series (lambda^6,
    // GRS80), not from PROJ, which was not at hand; see the ledger of the Poland plan. Within 2 degrees
    // of the central meridian it is good to well below the 2 mm tolerance.
    #[test]
    fn utm34_reference_points() {
        // Warsaw, 1.01 degrees east of the central meridian of zone 34.
        let warsaw = LatLon {
            lat: 52.2297,
            lon: 21.0122,
        };
        let p = Crs::Utm34.forward(warsaw);
        assert!((p.easting - 500_833.243).abs() < 0.002, "{p:?}");
        assert!((p.northing - 5_786_586.672).abs() < 0.002, "{p:?}");
        assert_eq!(Crs::Utm34.epsg(), 25834);
        assert_eq!(Crs::Utm34.utm_zone(), Some(34));
        assert_eq!(Crs::from_epsg(25834), Some(Crs::Utm34));
        let back = Crs::Utm34.inverse(p).unwrap();
        assert!((back.lat - warsaw.lat).abs() < 1e-9 && (back.lon - warsaw.lon).abs() < 1e-9);
    }

    #[test]
    fn utm35_and_utm36_for_finland() {
        // The central meridians are 27° and 33° E: easting 500 000 m on them.
        for (crs, zone, epsg, lon) in [(Crs::Utm35, 35, 25835, 27.0), (Crs::Utm36, 36, 25836, 33.0)]
        {
            assert_eq!((crs.utm_zone(), crs.epsg()), (Some(zone), epsg));
            assert_eq!(Crs::from_epsg(epsg), Some(crs));
            let p = crs.forward(LatLon { lat: 62.0, lon });
            assert!((p.easting - 500_000.0).abs() < 1e-6, "{p:?}");
        }
        // Helsinki is about 115 km west of the central meridian of zone 35.
        let helsinki = LatLon {
            lat: 60.1699,
            lon: 24.9384,
        };
        let p = Crs::Utm35.forward(helsinki);
        assert!(
            (p.easting - 385_500.0).abs() < 1000.0 && (p.northing - 6_672_000.0).abs() < 1000.0,
            "{p:?}"
        );
        let back = Crs::Utm35.inverse(p).unwrap();
        assert!((back.lat - helsinki.lat).abs() < 1e-9 && (back.lon - helsinki.lon).abs() < 1e-9);
        // The zone is never chosen by position.
        assert_eq!(Crs::for_position(helsinki), Crs::Utm34);
    }

    #[test]
    fn pl1992_reference_points() {
        for (lat, lon, e, n) in [
            (52.2297, 21.0122, 637_382.204, 486_757.210),
            (54.3520, 18.6466, 477_037.599, 720_936.521),
        ] {
            let p = Pl1992::forward(LatLon { lat, lon });
            assert!(
                (p.easting - e).abs() < 0.002,
                "easting {} vs {e}",
                p.easting
            );
            assert!(
                (p.northing - n).abs() < 0.002,
                "northing {} vs {n}",
                p.northing
            );
        }
    }

    #[test]
    fn pl1992_is_utm_on_meridian_19_scaled() {
        // The projection is linear in the scale factor: with the central meridian 19 degrees, the
        // northing and easting offsets of PL-1992 are those of a UTM-like projection times 0.9993 / 0.9996.
        let utm19 = TransverseMercator {
            ellipsoid: GRS80,
            lat0: 0.0,
            lon0: 19.0,
            k0: 0.9996,
            false_easting: 0.0,
            false_northing: 0.0,
        };
        for (lat, lon) in [(52.349, 14.556), (50.06, 19.94), (49.3, 22.5), (54.5, 18.0)] {
            let q = Pl1992::forward(LatLon { lat, lon });
            let (e, n) = utm19.forward(lat, lon);
            let ratio = 0.9993 / 0.9996;
            assert!(
                (q.easting - 500_000.0 - e * ratio).abs() < 1e-6,
                "{lat} {lon}"
            );
            assert!(
                (q.northing + 5_300_000.0 - n * ratio).abs() < 1e-6,
                "{lat} {lon}"
            );
        }
    }

    #[test]
    fn great_britain_projects_to_the_local_etrs89_utm_zone() {
        // Reference positions from PROJ (EPSG:4258 to EPSG:25829, 25830 and 25831).
        for (lat, lon, epsg, easting, northing) in [
            (57.9, -6.9, 25829, 624_463.079_371, 6_419_509.481_213),
            (51.5, -0.1, 25830, 701_277.665_129, 5_709_417.124_724),
            (52.6, 1.3, 25831, 384_865.208_484, 5_829_132.413_784),
        ] {
            let position = LatLon { lat, lon };
            let crs = Crs::for_position(position);
            assert_eq!(crs.epsg(), epsg);
            assert_eq!(Crs::from_epsg(epsg), Some(crs));
            let projected = crs.forward(position);
            assert!((projected.easting - easting).abs() < 0.001);
            assert!((projected.northing - northing).abs() < 0.001);
            let restored = crs.inverse(projected).unwrap();
            assert!((restored.lat - lat).abs() < 1e-8);
            assert!((restored.lon - lon).abs() < 1e-8);
        }
    }

    #[test]
    fn canary_islands_project_to_zone_28() {
        // Reference positions rounded to metres (EPSG:4258 to EPSG:25828).
        for (lat, lon, easting, northing) in [
            (28.468, -16.254, 377_235.0, 3_149_687.0), // Santa Cruz de Tenerife
            (28.10, -15.42, 458_742.0, 3_108_351.0),   // Las Palmas de Gran Canaria
        ] {
            let position = LatLon { lat, lon };
            let crs = Crs::for_position(position);
            assert_eq!(crs, Crs::Utm28);
            let projected = crs.forward(position);
            assert!((projected.easting - easting).abs() < 1.0, "{projected:?}");
            assert!((projected.northing - northing).abs() < 1.0, "{projected:?}");
            let restored = crs.inverse(projected).unwrap();
            assert!((restored.lat - lat).abs() < 1e-8 && (restored.lon - lon).abs() < 1e-8);
        }
        assert_eq!(Crs::Utm28.epsg(), 25828);
        assert_eq!(Crs::Utm28.utm_zone(), Some(28));
        assert_eq!(Crs::from_epsg(25828), Some(Crs::Utm28));
    }

    #[test]
    fn west_of_12_degrees_is_zone_28() {
        let at = |lat, lon| Crs::for_position(LatLon { lat, lon });
        assert_eq!(at(27.75, -18.0), Crs::Utm28); // El Hierro
        assert_eq!(at(28.47, -16.25), Crs::Utm28); // Tenerife
        assert_eq!(at(28.10, -15.42), Crs::Utm28); // Gran Canaria
        assert_eq!(at(28.0, -12.01), Crs::Utm28);
        assert_eq!(at(43.37, -8.40), Crs::Utm29); // A Coruña
        assert_eq!(at(38.72, -9.14), Crs::Utm29); // Lisbon
        assert_eq!(at(52.0, -12.0), Crs::Utm29);
    }

    #[test]
    fn for_position_picks_the_zone_by_longitude() {
        let at = |lon| Crs::for_position(LatLon { lat: 52.0, lon });
        assert_eq!(at(-6.01), Crs::Utm29);
        assert_eq!(at(-6.0), Crs::Utm30);
        assert_eq!(at(-0.01), Crs::Utm30);
        assert_eq!(at(0.0), Crs::Utm31);
        assert_eq!(at(5.99), Crs::Utm31);
        assert_eq!(at(6.0), Crs::Utm32);
        assert_eq!(at(11.99), Crs::Utm32);
        assert_eq!(at(12.0), Crs::Utm33);
        assert_eq!(at(17.99), Crs::Utm33);
        assert_eq!(at(18.0), Crs::Utm34);
        assert_eq!(at(24.1), Crs::Utm34);
    }
}
