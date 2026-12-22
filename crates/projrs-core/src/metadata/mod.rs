//! Identifiers, names, extents, and accuracy.

mod extent;
mod identifier;
mod name;

pub use extent::{Extent, GeographicBoundingBox, TemporalExtent, VerticalExtent};
pub use identifier::{Citation, Identifier, PositionalAccuracy};
pub use name::{canonicalize_name, is_closely_equivalent_name, is_equivalent_name};
