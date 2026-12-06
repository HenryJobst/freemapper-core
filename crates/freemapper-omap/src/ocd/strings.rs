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

/// The scale and the georeferencing of the first valid scale parameter string. A string without a
/// usable scale (`m`) is skipped as broken; real-world fields are used only when the string says
/// they are on (`r1`) and `x` and `y` are both usable. Without them the result has the scale only.
/// OCAD stores no declination and no combined scale factor, so those stay at their defaults.
/// Errors when no string gives a scale.
pub(crate) fn read_georef(strings: &[(i32, &[u8])]) -> Result<(MapGeoref, f64), OmapError> {
    for &(kind, s) in strings {
        if kind != STRING_SCALE_PAR {
            continue;
        }
        let Some(scale) = number(s, b'm', MAX_SCALE_DENOMINATOR).map(f64::round) else {
            continue;
        };
        if scale < 1.0 {
            continue;
        }
        let mut georef = MapGeoref {
            // Cast is exact: 1 <= scale <= 10^7.
            scale_denominator: scale as u32,
            ..MapGeoref::default()
        };
        let real_world = number(s, b'r', 1.0) == Some(1.0);
        if real_world
            && let (Some(x), Some(y)) = (number(s, b'x', MAX_COORD_M), number(s, b'y', MAX_COORD_M))
        {
            georef.ref_projected = Some((x, y));
            georef.grivation_deg = number(s, b'a', MAX_ANGLE_DEG).unwrap_or(0.0);
            georef.crs_spec = number(s, b'i', f64::from(u32::MAX))
                .filter(|v| v.fract() == 0.0)
                .and_then(|v| epsg_of_grid_code(v as i64))
                .map(|epsg| format!("+init=epsg:{epsg}"));
        }
        return Ok((georef, scale));
    }
    Err(OmapError::Unsupported(
        "the OCAD file has no usable scale parameter".to_owned(),
    ))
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
        for (code, epsg) in [(8007, 25832), (8008, 25833), (8009, 25834), (63003, 25830)] {
            let s = format!("\tm4000\tr1\tx1\ty2\ti{code}");
            let (g, _) = read(s.as_bytes()).unwrap();
            assert_eq!(g.crs_spec, Some(format!("+init=epsg:{epsg}")), "{code}");
        }
        let (g, _) = read(b"\tm4000\tr1\tx1\ty2\ti99999").unwrap();
        assert_eq!(g.crs_spec, None);
        assert_eq!(g.ref_projected, Some((1.0, 2.0)));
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
        let (g, _) = read(b"\tm4000\tr1\tx1\ty2\ta999\ti-1").unwrap();
        assert_eq!(g.ref_projected, Some((1.0, 2.0)));
        assert_eq!(g.grivation_deg, 0.0);
        assert_eq!(g.crs_spec, None);
        // Fields after a code-less field and a field with a lone code do not panic.
        assert!(read(b"\tm4000\t\tm\tx").is_ok());
    }
}
