// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! Constructors for conversion methods.

mod other;
mod projections;
mod projections_more;
mod transformations;

pub use transformations::{MolodenskyParameters, TimeDependentHelmert};

use super::{Conversion, MethodMapping, codes};
use crate::CoreError;
use crate::object::ObjectProperties;
use crate::unit::Measure;

/// False easting and northing of a conversion.
#[derive(Clone, Debug, PartialEq)]
pub struct FalseCoordinates {
    /// Easting at the false origin or projection centre.
    pub easting: Measure,
    /// Northing at the false origin or projection centre.
    pub northing: Measure,
}

/// The two points defining the natural origin line of a conversion.
#[derive(Clone, Debug, PartialEq)]
pub struct NaturalOriginPoints {
    /// Latitude of the first point.
    pub latitude_point1: Measure,
    /// Longitude of the first point.
    pub longitude_point1: Measure,
    /// Latitude of the second point.
    pub latitude_point2: Measure,
    /// Longitude of the second point.
    pub longitude_point2: Measure,
}

impl Conversion {
    pub(super) fn from_wkt2_method(
        properties: ObjectProperties,
        method: &str,
        values: Vec<Measure>,
    ) -> Result<Self, CoreError> {
        let mapping =
            MethodMapping::from_wkt2_name(method).ok_or(CoreError::UnknownMethod { code: 0 })?;
        Self::from_mapping(properties, mapping, values)
    }

    pub(super) fn from_other_method_code(
        properties: ObjectProperties,
        code: i32,
        values: Vec<Measure>,
    ) -> Result<Self, CoreError> {
        let mapping = MethodMapping::others()
            .iter()
            .find(|mapping| mapping.epsg_code == code)
            .ok_or(CoreError::UnknownMethod { code })?;
        Self::from_mapping(properties, mapping, values)
    }
}

impl Conversion {
    /// Creates a Transverse Mercator conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn transverse_mercator(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_TRANSVERSE_MERCATOR,
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Gauss Schreiber Transverse Mercator conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn gauss_schreiber_transverse_mercator(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Gauss Schreiber Transverse Mercator",
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Transverse Mercator (South Orientated) conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn transverse_mercator_south_oriented(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED,
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Two Point Equidistant conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn two_point_equidistant(
        properties: ObjectProperties,
        latitude_first_point: Measure,
        longitude_first_point: Measure,
        latitude_second_point: Measure,
        longitude_second_point: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Two Point Equidistant",
            vec![
                latitude_first_point,
                longitude_first_point,
                latitude_second_point,
                longitude_second_point,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates an Albers Equal Area conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn albers_equal_area(
        properties: ObjectProperties,
        latitude_false_origin: Measure,
        longitude_false_origin: Measure,
        latitude_first_parallel: Measure,
        latitude_second_parallel: Measure,
        easting_false_origin: Measure,
        northing_false_origin: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_ALBERS_EQUAL_AREA,
            vec![
                latitude_false_origin,
                longitude_false_origin,
                latitude_first_parallel,
                latitude_second_parallel,
                easting_false_origin,
                northing_false_origin,
            ],
        )
    }

    /// Creates a Tunisia Mapping Grid conversion.
    ///
    /// Upstream uses the EPSG code of the Tunisia Mining Grid method here.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn tunisia_mapping_grid(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Tunisia Mining Grid",
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Tunisia Mining Grid conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn tunisia_mining_grid(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Tunisia Mining Grid",
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Guam Projection conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn guam_projection(
        properties: ObjectProperties,
        latitude_nat_origin: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_GUAM_PROJECTION,
            vec![
                latitude_nat_origin,
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Bonne conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn bonne(
        properties: ObjectProperties,
        latitude_nat_origin: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_BONNE,
            vec![
                latitude_nat_origin,
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates an Azimuthal Equidistant conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn azimuthal_equidistant(
        properties: ObjectProperties,
        latitude_nat_origin: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            1125,
            vec![
                latitude_nat_origin,
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Lambert Conic Conformal (1SP) conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_conic_conformal_1sp(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP,
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Lambert Conic Conformal (1SP variant B) conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_conic_conformal_1sp_variant_b(
        properties: ObjectProperties,
        latitude_nat_origin: Measure,
        scale: Measure,
        latitude_false_origin: Measure,
        longitude_false_origin: Measure,
        easting_false_origin: Measure,
        northing_false_origin: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP_VARIANT_B,
            vec![
                latitude_nat_origin,
                scale,
                latitude_false_origin,
                longitude_false_origin,
                easting_false_origin,
                northing_false_origin,
            ],
        )
    }

    /// Creates a Lambert Conic Conformal (2SP) conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_conic_conformal_2sp(
        properties: ObjectProperties,
        latitude_false_origin: Measure,
        longitude_false_origin: Measure,
        latitude_first_parallel: Measure,
        latitude_second_parallel: Measure,
        easting_false_origin: Measure,
        northing_false_origin: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP,
            vec![
                latitude_false_origin,
                longitude_false_origin,
                latitude_first_parallel,
                latitude_second_parallel,
                easting_false_origin,
                northing_false_origin,
            ],
        )
    }

    /// Creates a Lambert Conic Conformal (2SP Michigan) conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_conic_conformal_2sp_michigan(
        properties: ObjectProperties,
        latitude_false_origin: Measure,
        longitude_false_origin: Measure,
        latitude_first_parallel: Measure,
        latitude_second_parallel: Measure,
        false_origin: FalseCoordinates,
        ellipsoid_scaling_factor: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP_MICHIGAN,
            vec![
                latitude_false_origin,
                longitude_false_origin,
                latitude_first_parallel,
                latitude_second_parallel,
                false_origin.easting,
                false_origin.northing,
                ellipsoid_scaling_factor,
            ],
        )
    }

    /// Creates a Lambert Conic Conformal (2SP Belgium) conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_conic_conformal_2sp_belgium(
        properties: ObjectProperties,
        latitude_false_origin: Measure,
        longitude_false_origin: Measure,
        latitude_first_parallel: Measure,
        latitude_second_parallel: Measure,
        easting_false_origin: Measure,
        northing_false_origin: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP_BELGIUM,
            vec![
                latitude_false_origin,
                longitude_false_origin,
                latitude_first_parallel,
                latitude_second_parallel,
                easting_false_origin,
                northing_false_origin,
            ],
        )
    }

    /// Creates a conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_cylindrical_equal_area_spherical(
        properties: ObjectProperties,
        latitude_first_parallel: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA_SPHERICAL,
            vec![
                latitude_first_parallel,
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_cylindrical_equal_area(
        properties: ObjectProperties,
        latitude_first_parallel: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA,
            vec![
                latitude_first_parallel,
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn cassini_soldner(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Cassini-Soldner",
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn equidistant_conic(
        properties: ObjectProperties,
        latitude_false_origin: Measure,
        longitude_false_origin: Measure,
        latitude_first_parallel: Measure,
        latitude_second_parallel: Measure,
        easting_false_origin: Measure,
        northing_false_origin: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Equidistant Conic",
            vec![
                latitude_false_origin,
                longitude_false_origin,
                latitude_first_parallel,
                latitude_second_parallel,
                easting_false_origin,
                northing_false_origin,
            ],
        )
    }

    /// Creates a conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn equidistant_cylindrical(
        properties: ObjectProperties,
        latitude_first_parallel: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_EQUIDISTANT_CYLINDRICAL,
            vec![
                latitude_first_parallel,
                Measure::new(0.0, crate::unit::UnitOfMeasure::DEGREE),
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn equidistant_cylindrical_spherical(
        properties: ObjectProperties,
        latitude_first_parallel: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL,
            vec![
                latitude_first_parallel,
                Measure::new(0.0, crate::unit::UnitOfMeasure::DEGREE),
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }
}
