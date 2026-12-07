# 0052. Security fixes are exempt from the two-week rule

Date: 2026-12-07
Status: Accepted

Amends ADR 0004.

## Context

ADR 0004 holds every third-party dependency at least two weeks old and pins the older version exactly when the
newest is younger. On 2026-12-07 RustSec published RUSTSEC-2026-0649 for `serde_json` 1.0.131 to 1.0.156:
deserializing a `RawValue` from a `Map` skips the JSON check. The fix, 1.0.157, appeared the same day. The
workspace pins `serde_json = "=1.0.154"`, so `cargo deny` fails here and in every app that builds against core,
and the rule forbids the one version that clears it.

## Decision

A version that fixes a RustSec advisory against a dependency in use may be pinned on the day it appears. The
pin's comment and the changelog name the advisory. The exemption covers the fixing release only; the next
ordinary update follows the two-week rule again.

The apps need the same exemption in their own dependency ADR, as they already do for ADR 0004.

## Consequences

- `serde_json` moves from `=1.0.154` to `=1.0.157` now, not on 2026-12-21.
- Cost if wrong: a fault in a fresh fix release reaches core and the apps at once. The tests and `cargo deny`
  stay the guard, as for a fresh core release under ADR 0004.

Source: user decision, 2026-12-07; RUSTSEC-2026-0649.
