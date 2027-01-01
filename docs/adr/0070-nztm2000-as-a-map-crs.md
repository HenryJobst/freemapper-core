# 0070. NZTM2000 as a map CRS

Date: 2027-01-01
Status: Accepted, extends [0015](0015-one-transverse-mercator.md)

## Context

freemapper is to make maps outside Europe, New Zealand first (freemapper#637). Its national data come in
NZTM2000 (EPSG:2193), a Transverse Mercator grid that is no UTM zone. `Crs` knew only ETRS89 / UTM zones.

## Decision

`Crs` gets one more fixed variant, `Nztm2000`, on the projection code of ADR 0015. A variant keeps `Crs`
`Copy` and lets the compiler list every `match`; a freely parameterised projection comes when a country needs
what a variant cannot express, such as another datum shift.

`Crs::utm_zone` returns `Option<u8>`, `None` for NZTM2000. NZGD2000 is treated as identical to WGS84, as
ETRS89 already is. `Crs::for_position` does not change: it never picks NZTM2000, an adapter names it.

## Consequences

- Apps that call `utm_zone` have to handle `None`.
- NZGD2000 and WGS84 drift apart by plate motion, about a metre in 2027. The New Zealand adapter measures the
  offset against its orthophoto.
