// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sports of the suite: how the routes of a map are drawn, whatever its kind.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Sportart: the sport a map is drawn for, as freemapper's glossary defines it. It is independent of the
/// [`crate::MapKind`]: a sprint map and a forest map can each be a foot orienteering map or an MTBO map.
/// The name is what `sport` in `freemapper.toml` and the command lines say. A sidecar without `sport`
/// belongs to a map of foot orienteering.
///
/// A name this version does not know is not a sport; see [`crate::SidecarSport::Unknown`].
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Sport {
    /// Foot orienteering, the default.
    #[default]
    Foot,
    /// Mountain bike orienteering (ISMTBOM).
    Mtbo,
}

impl Sport {
    /// Every sport, in the order a list shows them.
    pub const ALL: [Sport; 2] = [Sport::Foot, Sport::Mtbo];

    /// The lower-case name, as files and command lines write it.
    pub fn name(self) -> &'static str {
        match self {
            Sport::Foot => "foot",
            Sport::Mtbo => "mtbo",
        }
    }

    /// The sport with this name; the comparison is exact, so `MTBO` is no sport.
    pub fn from_name(name: &str) -> Option<Sport> {
        Sport::ALL.into_iter().find(|sport| sport.name() == name)
    }
}

impl fmt::Display for Sport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_are_exact() {
        for sport in Sport::ALL {
            assert_eq!(Sport::from_name(sport.name()), Some(sport));
            assert_eq!(sport.to_string(), sport.name());
        }
        assert_eq!(Sport::from_name("MTBO"), None);
        assert_eq!(Sport::from_name("ski"), None);
        assert_eq!(Sport::default(), Sport::Foot);
    }
}
