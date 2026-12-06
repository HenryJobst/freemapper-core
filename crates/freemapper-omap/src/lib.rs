// SPDX-License-Identifier: AGPL-3.0-or-later

//! OpenOrienteering Mapper maps: the map model, a reader for `.omap` and `.xmap` (XML, version 9),
//! a reader for OCAD files (`.ocd`, format 12 and later) and the embedded symbol sets ISSprOM 2019 and school map 2019.

// Copied from freemapper 743ce4b (freemapper-print ADR 0014); moved here from freemapper-print 918cec2
// (ADR 0012).

pub mod coord;
pub mod enlarge;
pub mod model;
pub mod ocd;
pub mod read;
pub mod symbol_set;
pub mod view;

pub use coord::MapCoord;
pub use model::{
    ImportNote, ImportSeverity, MapDocument, MapGeoref, MapObject, MapObjectKind, MapPart,
    PatternOrigin, TemplateKind, TemplateRef, closed_ring,
};
pub use symbol_set::{SymbolCode, SymbolSet};
pub use view::{Preset, SymbolColours, View, ViewError};

/// Deepest XML element nesting the readers accept. Real OOM files nest about a dozen levels; a
/// deeper file is broken or hostile, and the limit keeps parsing and dropping the element tree
/// from overflowing the stack.
pub const MAX_XML_DEPTH: usize = 256;

/// The error for a file nested deeper than [`MAX_XML_DEPTH`]. Public for other readers of OOM
/// XML, such as the renderer's symbol reader, so all of them report the same text.
pub fn too_deep() -> OmapError {
    OmapError::Xml(format!(
        "nesting too deep: more than {MAX_XML_DEPTH} levels of elements"
    ))
}

#[derive(Debug, thiserror::Error)]
pub enum OmapError {
    #[error("invalid OOM XML: {0}")]
    Xml(String),
    #[error("element <{0}> not found")]
    MissingElement(&'static str),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Unsupported(String),
}
