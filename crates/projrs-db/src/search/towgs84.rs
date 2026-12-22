// Upstream: PROJ/src/iso19111/factory.cpp

//! Wrong signs in the seven `TOWGS84` parameters.

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId};
use crate::values::{number, row_text};

use super::Search;

/// The columns of the parameters, in the order of `TOWGS84`.
const PARAMETERS: [&str; 7] = ["tx", "ty", "tz", "rx", "ry", "rz", "scale_difference"];

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Returns the parameters with the other sign of the rotations, if the
    /// database knows them only as a transformation of the other convention.
    /// Such parameters come from a definition that took the values of a
    /// coordinate frame rotation for those of a position vector
    /// transformation. The parameters are metres, arc-seconds, and parts per
    /// million, in the order of `TOWGS84`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn towgs84_with_rotations_corrected(
        &self,
        parameters: [f64; 7],
    ) -> Result<Option<[f64; 7]>, DatabaseError> {
        let [tx, ty, tz, rx, ry, rz, scale] = parameters;
        if rx == 0.0 && ry == 0.0 && rz == 0.0 {
            return Ok(None);
        }
        let rows = self.rows.scan(TableId::HelmertTransformationTable)?;
        let value = |row: &Row, name| {
            let position = TableId::HelmertTransformationTable.position(name);
            row.value(position).clone()
        };
        let is = |row: &Row, name, code: &str| row_text(&value(row, name)) == code;
        let has_usual_units = |row: &Row| {
            is(row, "method_auth_name", "EPSG")
                && is(row, "translation_uom_auth_name", "EPSG")
                && is(row, "translation_uom_code", "9001")
                && is(row, "rotation_uom_auth_name", "EPSG")
                && is(row, "rotation_uom_code", "9104")
                && is(row, "scale_difference_uom_auth_name", "EPSG")
                && is(row, "scale_difference_uom_code", "9202")
                && is(row, "deprecated", "0")
        };
        let has_values = |row: &Row, values: &[f64; 7]| {
            PARAMETERS.iter().zip(values).all(|(name, &wanted)| {
                number(&value(row, name))
                    .is_some_and(|found| (found - wanted).abs() <= 1e-8 * found.abs())
            })
        };
        // 9606 is the position vector and 9607 the coordinate frame
        // convention, both for geographic 2D CRSs.
        let uses = |code: &str| {
            rows.iter().any(|row| {
                has_usual_units(row) && is(row, "method_code", code) && has_values(row, &parameters)
            })
        };
        if !uses("9607") || uses("9606") {
            return Ok(None);
        }
        let turned = [tx, ty, tz, -rx, -ry, -rz, scale];
        let is_known = rows.iter().any(|row| {
            has_usual_units(row)
                && (is(row, "method_code", "9606") || is(row, "method_code", "9607"))
                && has_values(row, &turned)
        });
        Ok((!is_known).then_some(turned))
    }
}
