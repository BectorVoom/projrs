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
            return checked(CoordinateMetadata::create_with_epoch(crs, epoch));
        }
        checked(CoordinateMetadata::create(crs))
    }
}
