# 0048. ETRS89 / UTM zones for Great Britain

Date: 2026-12-03
Status: Accepted

Great Britain spans UTM zones 29N, 30N and 31N. A map uses the zone of its centre, keeping a single
metric grid across the whole project. The shared georeference crate makes EPSG:25829, EPSG:25830
and EPSG:25831 available through the existing ETRS89 Transverse Mercator implementation. The map
contract accepts these codes and the previously available zones 32N through 34N.

OSGB36 / British National Grid (EPSG:27700) is a source grid. Transforming terrain from it into the
map grid is the responsibility of the data provider integration.

Source: freemapper ADR 0231. Reference points were calculated independently with PROJ.
