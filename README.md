# freemapper-core

[Deutsche Version](README.de.md)


<!-- badges:start -->
[![Tests](https://img.shields.io/badge/Tests-1356-blue)](docs/tests.json) [![Test budget](https://img.shields.io/badge/Test_budget-2_min-blue)](docs/tests.json) [![Line coverage](https://img.shields.io/badge/Coverage-96.3%25-brightgreen)](docs/coverage.json) [![MSRV](https://img.shields.io/badge/MSRV-1.88-blue)](Cargo.toml) [![ADRs](https://img.shields.io/badge/ADRs-70-blue)](docs/adr/README.md) [![Hygiene](https://img.shields.io/badge/Hygiene-18-brightgreen)](scripts/check.sh) [![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-blue)](LICENSE)
<!-- badges:end -->

<!-- claude-cost:start -->
[![AI effort (Claude API): $0](https://img.shields.io/badge/AI%20effort%20%28Claude%20API%29-%240-8A2BE2)](docs/ai-cost/history.csv)
<!-- claude-cost:end -->

The libraries were built mostly in the sessions of the apps, above all freemapper and freemapper-courseplan, and that effort is counted there; this badge counts only sessions started directly in freemapper-core.

Shared libraries of the freemapper suite. Code that more than one of the apps needs is kept here once instead of
as a copy in each:

- [freemapper](https://github.com/HenryJobst/freemapper) – maps from open data,
- [freemapper-courseplan](https://github.com/HenryJobst/freemapper-courseplan) – course setting,
- [freemapper-print](https://github.com/HenryJobst/freemapper-print) – printing maps and courses.

The Android app [freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) takes the map to the tablet and back. It is written in Kotlin and does not use
these libraries.

## Status

The project is just starting. So far it contains `freemapper-contract`, `freemapper-course`, `freemapper-fs`, `freemapper-georef`,
`freemapper-omap`, `freemapper-printrules`, `freemapper-render`, `freemapper-rules`, `freemapper-text`, `freemapper-update` and `freemapper-web`; the other libraries are planned:

| Library | Content | comes from | Status |
|---|---|---|---|
| `freemapper-text` | program texts with Fluent, language detection | freemapper-courseplan | included |
| `freemapper-rules` | rule profiles for checks, read and validated against an app schema | freemapper-courseplan, freemapper-print | included |
| `freemapper-georef` | coordinates and coordinate systems: UTM projection (Transverse Mercator) for ETRS89 and WGS84, EPSG:25828 to 25836, NZTM2000 (EPSG:2193), forward and inverse, bounding boxes, tile names; no dependencies | freemapper, freemapper-print | included |
| `freemapper-fs` | writing, copying and removing inside the project folder without following a link | freemapper | included |
| `freemapper-omap` | map model, reading .omap, embedded symbol sets ISSprOM 2019 and school map 2019; no writer yet | freemapper, freemapper-print | included |
| `freemapper-render` | map rendering: drawing OOM symbols, the page builder, the page model, PDF and SVG output, hit test, the embedded Arimo font | freemapper-print | included |
| `freemapper-printrules` | print rules as data: map kinds, symbol size table by print scale, north-line spacing, course symbol sizes of the profile `iof-print` | freemapper-print | included |
| `freemapper-web` | shell for local web pages: server on 127.0.0.1 or an address of the network with token path, host and origin checks, security headers, embedded assets, opening the browser; the suite page frame (shared CSS and modules under `/{token}/suite/`, revision, language of the page texts, page rules check) | freemapper, freemapper-courseplan | included |
| `freemapper-contract` | contract between freemapper and its readers: map kind, sidecar reader, reserved words, object classes, census, vocabulary and rules for map and sidecar file; with the feature `fixtures`, five maps written by freemapper with their expected values for the apps' tests | freemapper | included |
| `freemapper-course` | courses, reading .ppen and IOF XML, fitting to the map, number placement for a whole course, cutting at map exchanges, control description symbols; also writes .ppen, new or as a patch of an existing file | freemapper-print, freemapper-courseplan | included |
| `freemapper-update` | self-update from signed releases: manifest, minisign check against a key list, versions, host rule, check record and mode, swapping the executable with a way back; the apps bring the network through `UpdateSource` | freemapper | included |

## Use

The apps include the libraries they need through git with a fixed version:

```toml
freemapper-text = { git = "https://github.com/HenryJobst/freemapper-core", tag = "v0.5.1" }
freemapper-rules = { git = "https://github.com/HenryJobst/freemapper-core", tag = "v0.5.1" }
```

To change an app and a library together, check freemapper-core out next to the app (`../freemapper-core`) and
point the app's `Cargo.toml` at the local folder for the time being:

```toml
[patch."https://github.com/HenryJobst/freemapper-core"]
freemapper-text = { path = "../freemapper-core/crates/freemapper-text" }
freemapper-rules = { path = "../freemapper-core/crates/freemapper-rules" }
```

The entry is for development only. It comes out again before the app is merged, once the change is released in
freemapper-core and the app pins the new version (decision 0006).

Decisions are in [`docs/adr/`](docs/adr/README.md), changes in the [changelog](CHANGELOG.md).

## Licence

AGPL-3.0-or-later, see [LICENSE](LICENSE). The OpenOrienteering Mapper symbol sets and fixtures keep their own licence, GPL-3.0 (listed beside them).
