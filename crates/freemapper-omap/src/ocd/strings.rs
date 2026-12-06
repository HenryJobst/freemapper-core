// SPDX-License-Identifier: AGPL-3.0-or-later

//! Parameter strings of an OCAD file: the scale parameter (type 1039) and the colour count (type 9).
//! Format reference sections 2.2, 4 and 6. A parameter string is a first field, then fields of one
//! code character plus a value, all separated by TAB.

use crate::{MapGeoref, OmapError};

/// String type of the scale parameter (georeferencing).
const STRING_SCALE_PAR: i32 = 1039;
/// String type of a colour.
#[cfg_attr(not(test), allow(dead_code))]
const STRING_COLOUR: i32 = 9;
/// Largest scale denominator the reader takes (1:10,000,000 and coarser is no printable map).
const MAX_SCALE_DENOMINATOR: f64 = 10_000_000.0;
/// Largest absolute real-world coordinate in metres. UTM and national grids stay far below it.
const MAX_COORD_M: f64 = 1.0e9;
/// Largest absolute grivation in degrees.
const MAX_ANGLE_DEG: f64 = 360.0;

/// The EPSG code of OCAD's grid and zone code (`grid * 1000 + zone`), the inverse of the table in
/// freemapper's OCAD writer (`ocad_grid_code`, from OpenOrienteering's grid table as documented in
/// the format reference section 6). `None` for a code the table does not know.
fn epsg_of_grid_code(code: i64) -> Option<u32> {
    match code {
        63002 => Some(25829),
        63003 => Some(25830),
        63004 => Some(25831),
        8007 => Some(25832),
        8008 => Some(25833),
        8009 => Some(25834),
        _ => None,
    }
}

/// The value of the field with this code, as text; the first field (before the first TAB) is the
/// string's own name and carries no code. A value that is no UTF-8 is skipped.
fn field(s: &[u8], code: u8) -> Option<&str> {
    s.split(|&b| b == b'\t')
        .skip(1)
        .find(|f| f.first() == Some(&code))
        .and_then(|f| std::str::from_utf8(&f[1..]).ok())
}

/// A finite number of the field, `.` as the decimal separator, within `limit` in absolute value.
fn number(s: &[u8], code: u8, limit: f64) -> Option<f64> {
    let v: f64 = field(s, code)?.trim().parse().ok()?;
    (v.is_finite() && v.abs() <= limit).then_some(v)
}

/// Largest grid and zone code (`i`) the reader looks up; the table knows five-digit codes only.
const MAX_GRID_CODE: f64 = u32::MAX as f64;

/// The scale and georeferencing of one scale parameter string, `None` when it has no usable scale.
/// Real-world fields count only when the string says they are on (`r1`), `x` and `y` are both
/// usable and `a`, if present, is usable too: a position without its angle would put the map in the
/// wrong place, so a string with a bad `a` gives the scale only. The offsets `b` and `c` (GPS only,
/// reference 6) are ignored; they are zero in files freemapper writes. OCAD stores no declination
/// and no combined scale factor, so those stay at their defaults.
fn read_one(s: &[u8]) -> Option<(MapGeoref, f64)> {
    let scale = number(s, b'm', MAX_SCALE_DENOMINATOR).map(f64::round)?;
    if scale < 1.0 {
        return None;
    }
    let mut georef = MapGeoref {
        // Cast is exact: 1 <= scale <= 10^7.
        scale_denominator: scale as u32,
        ..MapGeoref::default()
    };
    if number(s, b'r', 1.0) == Some(1.0)
        && let (Some(x), Some(y)) = (number(s, b'x', MAX_COORD_M), number(s, b'y', MAX_COORD_M))
    {
        let grivation = match field(s, b'a') {
            None => Some(0.0),
            Some(_) => number(s, b'a', MAX_ANGLE_DEG),
        };
        if let Some(grivation) = grivation {
            georef.ref_projected = Some((x, y));
            georef.grivation_deg = grivation;
            // An unknown or missing grid code leaves the CRS open: position known, CRS unknown.
            georef.crs_spec = number(s, b'i', MAX_GRID_CODE)
                .filter(|v| v.fract() == 0.0)
                .and_then(|v| epsg_of_grid_code(v as i64))
                .map(|epsg| format!("+init=epsg:{epsg}"));
        }
    }
    Some((georef, scale))
}

/// The scale and the georeferencing of the best scale parameter string: the first one with a
/// usable scale and a usable position, else the first one with a usable scale (scale only). A
/// string without a usable scale (`m`) is skipped as broken. Errors when no string gives a scale.
pub(crate) fn read_georef(strings: &[(i32, &[u8])]) -> Result<(MapGeoref, f64), OmapError> {
    let mut first = None;
    for &(kind, s) in strings {
        if kind != STRING_SCALE_PAR {
            continue;
        }
        match read_one(s) {
            Some(found) if found.0.ref_projected.is_some() => return Ok(found),
            Some(found) => {
                first.get_or_insert(found);
            }
            None => {}
        }
    }
    first.ok_or_else(|| {
        OmapError::Unsupported("the OCAD file has no usable scale parameter".to_owned())
    })
}

/// How many colour strings the file lists; only a cross-check, the colours come from the symbol set.
/// Kept for the comparison with Mapper and for stage 2 (symbols translated with their colours);
/// the stage 1 reader does not call it.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn read_colour_count(strings: &[(i32, &[u8])]) -> usize {
    strings.iter().filter(|(k, _)| *k == STRING_COLOUR).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &[u8] =
        b"\tm4000\tg25.0000\tr1\tx413500\ty5824200\ta5.37000000\td100.000000\ti8008\tb0.00\tc0.00";

    fn read(s: &[u8]) -> Result<(MapGeoref, f64), OmapError> {
        read_georef(&[(STRING_SCALE_PAR, s)])
    }

    #[test]
    fn scale_and_grivation_are_read() {
        let (g, scale) = read(FULL).unwrap();
        assert_eq!(scale, 4000.0);
        assert_eq!(g.scale_denominator, 4000);
        assert_eq!(g.grivation_deg, 5.37);
        assert_eq!(g.ref_projected, Some((413500.0, 5824200.0)));
        assert_eq!(g.declination_deg, 0.0);
        assert_eq!(g.combined_scale_factor, 1.0);
        assert_eq!(g.map_ref_mm, (0.0, 0.0));
        // OCAD's own notation with two decimals.
        let (g, scale) = read(b"\tm10000.00\tr1\tx0.00\ty0.00\ta0.000000").unwrap();
        assert_eq!((scale, g.scale_denominator), (10000.0, 10000));
        assert_eq!(g.ref_projected, Some((0.0, 0.0)));
    }

    #[test]
    fn epsg_code_gives_crs_spec() {
        for (code, epsg) in [
            (63002, 25829),
            (63003, 25830),
            (63004, 25831),
            (8007, 25832),
            (8008, 25833),
            (8009, 25834),
        ] {
            let s = format!("\tm4000\tr1\tx1\ty2\ti{code}");
            let (g, _) = read(s.as_bytes()).unwrap();
            assert_eq!(g.crs_spec, Some(format!("+init=epsg:{epsg}")), "{code}");
        }
        // An unknown code keeps the position and leaves the CRS open (never a guessed UTM zone).
        for i in [
            &b"\ti99999"[..],
            b"\ti8008.5",
            b"\ti-1",
            b"\ti4294967296",
            b"",
        ] {
            let mut s = b"\tm4000\tr1\tx1\ty2".to_vec();
            s.extend_from_slice(i);
            let (g, _) = read(&s).unwrap();
            assert_eq!(g.crs_spec, None);
            assert_eq!(g.ref_projected, Some((1.0, 2.0)));
        }
    }

    #[test]
    fn negative_grivation_keeps_its_sign() {
        let (g, _) = read(b"\tm4000\tr1\tx1\ty2\ta-5.37").unwrap();
        assert_eq!(g.grivation_deg, -5.37);
        let (g, _) = read(b"\tm4000\tr1\tx1\ty2").unwrap();
        assert_eq!(g.grivation_deg, 0.0);
        assert_eq!(g.ref_projected, Some((1.0, 2.0)));
    }

    #[test]
    fn bad_grivation_drops_the_position() {
        // A position without its angle would put the map in the wrong place; the scale stays.
        for a in ["a999", "a5,37", "aabc", "a", "anan"] {
            let s = format!("\tm4000\tr1\tx1\ty2\ti8008\t{a}");
            let (g, scale) = read(s.as_bytes()).unwrap();
            assert_eq!(scale, 4000.0, "{a}");
            assert_eq!(
                g,
                MapGeoref {
                    scale_denominator: 4000,
                    ..MapGeoref::default()
                },
                "{a}"
            );
        }
    }

    #[test]
    fn scale_is_rounded_to_the_nearest_whole_number() {
        for (m, want) in [
            ("4000.4", 4000),
            ("4000.5", 4001),
            ("4000.6", 4001),
            ("1", 1),
        ] {
            let s = format!("\tm{m}");
            assert_eq!(read(s.as_bytes()).unwrap().0.scale_denominator, want, "{m}");
        }
        // Rounds to 0: no usable scale.
        assert!(read(b"\tm0.4").is_err());
        assert!(read(b"\tm-4000").is_err());
        assert!(read(b"\tm10000000").is_ok());
        assert!(read(b"\tm10000001").is_err());
    }

    #[test]
    fn field_limits_include_their_boundary() {
        let pos = |s: &[u8]| read(s).unwrap().0.ref_projected;
        // `r` is on only for exactly 1.
        for r in ["r2", "r-1", "r0.5", "r0", "r1.0001"] {
            let s = format!("\tm4000\t{r}\tx1\ty2");
            assert_eq!(pos(s.as_bytes()), None, "{r}");
        }
        assert_eq!(pos(b"\tm4000\tr1.0\tx1\ty2"), Some((1.0, 2.0)));
        // `a` up to 360 degrees, `x` and `y` up to 1e9 metres, both signs.
        assert_eq!(
            read(b"\tm4000\tr1\tx1\ty2\ta360").unwrap().0.grivation_deg,
            360.0
        );
        assert_eq!(
            read(b"\tm4000\tr1\tx1\ty2\ta-360").unwrap().0.grivation_deg,
            -360.0
        );
        assert_eq!(
            read(b"\tm4000\tr1\tx1\ty2\ta360.001")
                .unwrap()
                .0
                .ref_projected,
            None
        );
        assert_eq!(
            pos(b"\tm4000\tr1\tx1000000000\ty-1000000000"),
            Some((1e9, -1e9))
        );
        assert_eq!(pos(b"\tm4000\tr1\tx1000000001\ty0"), None);
        assert_eq!(pos(b"\tm4000\tr1\tx0\ty1000000001"), None);
    }

    #[test]
    fn a_scale_only_string_does_not_hide_a_full_one() {
        let strings: Vec<(i32, &[u8])> = vec![
            (STRING_SCALE_PAR, b"\tm15000"),
            (STRING_SCALE_PAR, FULL),
            (STRING_SCALE_PAR, b"\tm5000\tr1\tx9\ty9"),
        ];
        let (g, scale) = read_georef(&strings).unwrap();
        assert_eq!(
            (scale, g.ref_projected),
            (4000.0, Some((413500.0, 5824200.0)))
        );
        // Without a full string the first usable scale wins.
        let (g, scale) = read_georef(&strings[..1]).unwrap();
        assert_eq!((scale, g.ref_projected), (15000.0, None));
        let two: Vec<(i32, &[u8])> = vec![
            (STRING_SCALE_PAR, b"\tm15000"),
            (STRING_SCALE_PAR, b"\tm9000"),
        ];
        assert_eq!(read_georef(&two).unwrap().1, 15000.0);
        // A string with a bad angle counts as scale-only.
        let bad: Vec<(i32, &[u8])> = vec![
            (STRING_SCALE_PAR, b"\tm1000\tr1\tx1\ty2\ta999"),
            (STRING_SCALE_PAR, FULL),
        ];
        assert_eq!(read_georef(&bad).unwrap().1, 4000.0);
    }

    #[test]
    fn missing_georef_gives_scale_only() {
        for s in [
            &b"\tm15000"[..],
            b"\tm15000\tr0\tx5\ty6\ta3\ti8008",
            b"\tm15000\tr1\tx5",
        ] {
            let (g, scale) = read(s).unwrap();
            assert_eq!(scale, 15000.0);
            assert_eq!(
                g,
                MapGeoref {
                    scale_denominator: 15000,
                    ..MapGeoref::default()
                },
                "{}",
                String::from_utf8_lossy(s)
            );
        }
    }

    #[test]
    fn broken_string_is_skipped_not_fatal() {
        let good = FULL;
        let strings: Vec<(i32, &[u8])> = vec![
            (STRING_SCALE_PAR, b"\tmabc\tr1"),
            (STRING_SCALE_PAR, b"\xff\xfe\tm\xff"),
            (STRING_SCALE_PAR, b"\tm0"),
            (STRING_SCALE_PAR, b"\tmnan"),
            (STRING_SCALE_PAR, b"\tm1e99"),
            (STRING_SCALE_PAR, b""),
            (STRING_COLOUR, b"Black\tn0"),
            (STRING_SCALE_PAR, good),
        ];
        let (g, scale) = read_georef(&strings).unwrap();
        assert_eq!((scale, g.scale_denominator), (4000.0, 4000));
        assert_eq!(read_colour_count(&strings), 1);
        // Only broken strings, or none: an error, not a panic.
        assert!(read_georef(&strings[..6]).is_err());
        assert!(read_georef(&[]).is_err());
    }

    #[test]
    fn bad_real_world_fields_are_dropped_not_fatal() {
        let (g, _) = read(b"\tm4000\tr1\tx1e300\ty5").unwrap();
        assert_eq!(g.ref_projected, None);
        // Fields after a code-less field and a field with a lone code do not panic.
        assert!(read(b"\tm4000\t\tm\tx").is_ok());
    }
}
