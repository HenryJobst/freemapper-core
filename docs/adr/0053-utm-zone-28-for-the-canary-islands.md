# 0053. UTM zone 28 for the Canary Islands

Date: 2026-12-07
Status: Accepted

The Spain adapter of freemapper (freemapper ADR 0245) covers the Canary Islands, which lie in UTM zone 28N
between about 18.2° W and 13.3° W. Mainland Spain uses ETRS89 zones 29N to 31N, which `Crs` already knows
(ADR 0048).

- `Crs::Utm28` is ETRS89 / UTM zone 28N (EPSG:25828), projected through the same Transverse Mercator code as
  the other zones. The islands' own datum REGCAN95 (EPSG:4083 for zone 28N) agrees with ETRS89 to well under
  1 m, so a map there uses EPSG:25828 and no separate CRS.
- `Crs::for_position` picks zone 28 west of 12° W. Everything the apps map east of that (Galicia, Portugal)
  stays in zone 29.
- The OCAD reader maps grid code 63001 to EPSG:25828, the entry of OpenOrienteering's grid table
  (`ocd_georef_fields.cpp`: `{ OcdGrid::UtmEtrs89, 1, 25828 }`). freemapper's OCAD writer adds the same code.
- The map contract accepts EPSG:25828 through 25834.

Consequences: `Crs` gains a variant, so code in the apps that matches it exhaustively (freemapper's OCAD
grid-code table) must add a branch when it pins this release. `utm_from_crs` read EPSG:25828 already.
