# 0061. The sport in the contract

Date: 2026-12-20
Status: Accepted, extends ADR 0018

## Context

freemapper draws a map for foot orienteering or, since ADR 0257 of freemapper, for MTBO (`--sport mtbo`),
whatever the kind of map. The sidecar `freemapper.toml` already holds `sport = "mtbo"` for such a map, but the
contract names only `map_kind`. freemapper-print and freemapper-courseplan therefore cannot tell an MTBO map
from a foot map: the paper size, the rule profile and the control descriptions differ between the sports.

## Decision

- `freemapper-contract` has `Sport` (`foot`, `mtbo`) next to `MapKind`, with the same name functions.
- The sidecar key `sport` is a contract key (`KEY_SPORT`, in `CONTRACT_KEYS`). `Sidecar::sport` holds
  `SidecarSport`: `Absent`, `Known` or `Unknown`, as `map_kind` does.
- A sidecar without `sport` is a foot orienteering map: freemapper writes the key for MTBO only, and every
  map written before stays valid. `Sidecar::sport()` gives `Foot` for it and `None` for a name this version
  does not know; a reader then takes no sport from the sidecar and reports no error.
- The key is in the vocabulary of a map only when the sidecar has it, so no fixture changes.

## Consequences

- The apps read the sport from the same place and need no copy of the name list.
- freemapper pins the next release of core and uses `Sport` of the contract in place of its own enum.
- A third sport is a new variant and a minor step; readers of an older version see `Unknown`.
