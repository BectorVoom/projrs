// Upstream: PROJ/src/iso19111/io.cpp

//! Reads coordinate metadata from WKT.

use super::{Read, State, checked, error, number, only_child};
use crate::ParseErrorKind;
use crate::coordinate_metadata::CoordinateMetadata;
use crate::wkt::WktNode;

impl State<'_> {
    /// Reads coordinate metadata from a `COORDINATEMETADATA` node.
    pub(super) fn coordinate_metadata(&mut self, node: &WktNode) -> Read<CoordinateMetadata> {
        let mut children = node.children().iter();
        let Some(first) = children.next() else {
            return Err(error(node, ParseErrorKind::NotEnoughChildren));
        };
        let Some(crs) = self.crs(first)? else {
            return Err(error(first, ParseErrorKind::UnexpectedContent));
        };
        if let Some(epoch_node) = node.child("EPOCH") {
            let Some(value) = only_child(epoch_node) else {
                return Err(error(epoch_node, ParseErrorKind::UnexpectedContent));
            };
            let epoch = number(value).map_err(|_| error(value, ParseErrorKind::InvalidNumber))?;
            let takes_epoch = self
                .lookup
                .and_then(|lookup| lookup.get(lookup.catalog().takes_epoch(&crs)))
                .unwrap_or(false);
            return checked(
                node,
                CoordinateMetadata::create_with_epoch_allowing_point_motion(
                    crs,
                    epoch,
                    takes_epoch,
                ),
            );
        }
        checked(node, CoordinateMetadata::create(crs))
    }
}
