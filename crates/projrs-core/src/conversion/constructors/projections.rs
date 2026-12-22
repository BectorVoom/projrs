// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! Projection conversion constructors.

use super::Conversion;
use super::{FalseCoordinates, NaturalOriginPoints, codes};
use crate::CoreError;
use crate::object::ObjectProperties;
use crate::unit::Measure;

impl Conversion {
    /// Creates a Eckert I.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn eckert_i(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Eckert I",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Eckert Ii.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn eckert_ii(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Eckert II",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Eckert Iii.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn eckert_iii(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Eckert III",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Eckert Iv.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn eckert_iv(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Eckert IV",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Eckert V.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn eckert_v(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Eckert V",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Eckert Vi.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn eckert_vi(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Eckert VI",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Gall.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn gall(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Gall Stereographic",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Goode Homolosine.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn goode_homolosine(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Goode Homolosine",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Interrupted Goode Homolosine.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn interrupted_goode_homolosine(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Interrupted Goode Homolosine",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Geostationary Satellite Sweep X.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn geostationary_satellite_sweep_x(
        properties: ObjectProperties,
        center_long: Measure,
        height: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Geostationary Satellite (Sweep X)",
            vec![center_long, height, false_easting, false_northing],
        )
    }

    /// Creates a Geostationary Satellite Sweep Y.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn geostationary_satellite_sweep_y(
        properties: ObjectProperties,
        center_long: Measure,
        height: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Geostationary Satellite (Sweep Y)",
            vec![center_long, height, false_easting, false_northing],
        )
    }

    /// Creates a Hotine Oblique Mercator Variant A.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn hotine_oblique_mercator_variant_a(
        properties: ObjectProperties,
        latitude_projection_centre: Measure,
        longitude_projection_centre: Measure,
        azimuth_initial_line: Measure,
        angle_from_rectified_to_skrew_grid: Measure,
        scale: Measure,
        false_coordinates: FalseCoordinates,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A,
            vec![
                latitude_projection_centre,
                longitude_projection_centre,
                azimuth_initial_line,
                angle_from_rectified_to_skrew_grid,
                scale,
                false_coordinates.easting,
                false_coordinates.northing,
            ],
        )
    }

    /// Creates a Hotine Oblique Mercator Variant B.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn hotine_oblique_mercator_variant_b(
        properties: ObjectProperties,
        latitude_projection_centre: Measure,
        longitude_projection_centre: Measure,
        azimuth_initial_line: Measure,
        angle_from_rectified_to_skrew_grid: Measure,
        scale: Measure,
        projection_centre: FalseCoordinates,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B,
            vec![
                latitude_projection_centre,
                longitude_projection_centre,
                azimuth_initial_line,
                angle_from_rectified_to_skrew_grid,
                scale,
                projection_centre.easting,
                projection_centre.northing,
            ],
        )
    }

    /// Creates a Hotine Oblique Mercator Two Point Natural Origin.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn hotine_oblique_mercator_two_point_natural_origin(
        properties: ObjectProperties,
        latitude_projection_centre: Measure,
        points: NaturalOriginPoints,
        scale: Measure,
        projection_centre: FalseCoordinates,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Hotine Oblique Mercator Two Point Natural Origin",
            vec![
                latitude_projection_centre,
                points.latitude_point1,
                points.longitude_point1,
                points.latitude_point2,
                points.longitude_point2,
                scale,
                projection_centre.easting,
                projection_centre.northing,
            ],
        )
    }

    /// Creates a Laborde Oblique Mercator.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn laborde_oblique_mercator(
        properties: ObjectProperties,
        latitude_projection_centre: Measure,
        longitude_projection_centre: Measure,
        azimuth_initial_line: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Laborde Oblique Mercator",
            vec![
                latitude_projection_centre,
                longitude_projection_centre,
                azimuth_initial_line,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Krovak North Oriented.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn krovak_north_oriented(
        properties: ObjectProperties,
        latitude_projection_centre: Measure,
        longitude_of_origin: Measure,
        colatitude_cone_axis: Measure,
        latitude_pseudo_standard_parallel: Measure,
        scale_factor_pseudo_standard_parallel: Measure,
        false_coordinates: FalseCoordinates,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_KROVAK_NORTH_ORIENTED,
            vec![
                latitude_projection_centre,
                longitude_of_origin,
                colatitude_cone_axis,
                latitude_pseudo_standard_parallel,
                scale_factor_pseudo_standard_parallel,
                false_coordinates.easting,
                false_coordinates.northing,
            ],
        )
    }

    /// Creates a Krovak.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn krovak(
        properties: ObjectProperties,
        latitude_projection_centre: Measure,
        longitude_of_origin: Measure,
        colatitude_cone_axis: Measure,
        latitude_pseudo_standard_parallel: Measure,
        scale_factor_pseudo_standard_parallel: Measure,
        false_coordinates: FalseCoordinates,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_KROVAK,
            vec![
                latitude_projection_centre,
                longitude_of_origin,
                colatitude_cone_axis,
                latitude_pseudo_standard_parallel,
                scale_factor_pseudo_standard_parallel,
                false_coordinates.easting,
                false_coordinates.northing,
            ],
        )
    }

    /// Creates a Lambert Azimuthal Equal Area.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn lambert_azimuthal_equal_area(
        properties: ObjectProperties,
        latitude_nat_origin: Measure,
        longitude_nat_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA,
            vec![
                latitude_nat_origin,
                longitude_nat_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Miller Cylindrical.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn miller_cylindrical(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Miller Cylindrical",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Mercator Variant A.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn mercator_variant_a(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_MERCATOR_VARIANT_A,
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Mercator Variant B.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn mercator_variant_b(
        properties: ObjectProperties,
        latitude_first_parallel: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_MERCATOR_VARIANT_B,
            vec![
                latitude_first_parallel,
                center_long,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Popular Visualisation Pseudo Mercator.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn popular_visualisation_pseudo_mercator(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR,
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Mercator Spherical.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn mercator_spherical(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_MERCATOR_SPHERICAL,
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Mollweide.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn mollweide(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Mollweide",
            vec![center_long, false_easting, false_northing],
        )
    }
}
