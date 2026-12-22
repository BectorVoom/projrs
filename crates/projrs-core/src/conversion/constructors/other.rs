// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! Other conversion constructors.

use super::Conversion;
use super::codes;
use crate::CoreError;
use crate::object::ObjectProperties;
use crate::unit::Measure;

impl Conversion {
    /// Creates a Change Vertical Unit conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn change_vertical_unit(
        properties: ObjectProperties,
        factor: Option<Measure>,
    ) -> Result<Self, CoreError> {
        match factor {
            Some(factor) => Self::from_other_method_code(
                properties,
                codes::METHOD_CHANGE_VERTICAL_UNIT,
                vec![factor],
            ),
            None => Self::from_other_method_code(
                properties,
                codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR,
                vec![],
            ),
        }
    }

    /// Creates a Height Depth Reversal conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn height_depth_reversal(properties: ObjectProperties) -> Result<Self, CoreError> {
        Self::from_other_method_code(properties, codes::METHOD_HEIGHT_DEPTH_REVERSAL, vec![])
    }

    /// Creates an Axis Order Reversal 3d conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn axis_order_reversal(
        properties: ObjectProperties,
        is_3d: bool,
    ) -> Result<Self, CoreError> {
        let code = if is_3d {
            codes::METHOD_AXIS_ORDER_REVERSAL_3D
        } else {
            codes::METHOD_AXIS_ORDER_REVERSAL_2D
        };
        Self::from_other_method_code(properties, code, vec![])
    }

    /// Creates a Geographic Geocentric conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn geographic_geocentric(properties: ObjectProperties) -> Result<Self, CoreError> {
        Self::from_other_method_code(properties, codes::METHOD_GEOGRAPHIC_GEOCENTRIC, vec![])
    }

    /// Creates a Geographic2d Offsets conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn geographic_2d_offsets(
        properties: ObjectProperties,
        offset_lat: Measure,
        offset_long: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_other_method_code(
            properties,
            codes::METHOD_GEOGRAPHIC2D_OFFSETS,
            vec![offset_lat, offset_long],
        )
    }

    /// Creates a Geographic3d Offsets conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn geographic_3d_offsets(
        properties: ObjectProperties,
        offset_lat: Measure,
        offset_long: Measure,
        offset_height: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_other_method_code(
            properties,
            codes::METHOD_GEOGRAPHIC3D_OFFSETS,
            vec![offset_lat, offset_long, offset_height],
        )
    }

    /// Creates a Geographic2d With Height Offsets conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn geographic_2d_with_height_offsets(
        properties: ObjectProperties,
        offset_lat: Measure,
        offset_long: Measure,
        offset_height: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_other_method_code(
            properties,
            codes::METHOD_GEOGRAPHIC2D_WITH_HEIGHT_OFFSETS,
            vec![offset_lat, offset_long, offset_height],
        )
    }

    /// Creates a Vertical Offset conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn vertical_offset(
        properties: ObjectProperties,
        offset_height: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(properties, "Vertical Offset", vec![offset_height])
    }
}
