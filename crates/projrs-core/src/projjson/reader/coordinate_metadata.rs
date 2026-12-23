// Upstream: PROJ/src/iso19111/io.cpp

//! Reads coordinate metadata from PROJJSON.

use super::member::{self, Object};
use super::{ProjJsonObject, Read, State, checked, error};
use crate::ParseErrorKind;
use crate::coordinate_metadata::CoordinateMetadata;

impl State<'_> {
    /// Reads coordinate metadata from a `CoordinateMetadata` object.
    pub(super) fn coordinate_metadata(&mut self, json: &Object) -> Read<CoordinateMetadata> {
        let crs_json = member::object(json, "crs")?;
        let crs = match self.object(crs_json)? {
            ProjJsonObject::Crs(crs) => crs,
            _ => return Err(error(ParseErrorKind::UnexpectedContent)),
        };
        if let Some(epoch) = json.get("coordinateEpoch") {
            let Some(epoch) = epoch.as_f64() else {
                return Err(error(ParseErrorKind::WrongType {
                    key: "coordinateEpoch",
                }));
            };
            let takes_epoch = self
                .lookup
                .and_then(|lookup| lookup.get(lookup.catalog().takes_epoch(&crs)))
                .unwrap_or(false);
            return checked(CoordinateMetadata::create_with_epoch_allowing_point_motion(
                crs,
                epoch,
                takes_epoch,
            ));
        }
        checked(CoordinateMetadata::create(crs))
    }
}
