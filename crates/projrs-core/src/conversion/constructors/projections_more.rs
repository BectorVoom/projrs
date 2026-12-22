// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! More projection conversion constructors.

use super::Conversion;
use super::codes;
use crate::CoreError;
use crate::object::ObjectProperties;
use crate::unit::Measure;

impl Conversion {
    /// Creates a New Zealand Mapping Grid.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn new_zealand_mapping_grid(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_NZMG,
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Oblique Stereographic.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn oblique_stereographic(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_OBLIQUE_STEREOGRAPHIC,
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Orthographic.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn orthographic(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_ORTHOGRAPHIC,
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Local Orthographic.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn local_orthographic(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        azimuth_initial_line: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Local Orthographic",
            vec![
                center_lat,
                center_long,
                azimuth_initial_line,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a American Polyconic.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn american_polyconic(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_AMERICAN_POLYCONIC,
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Polar Stereographic Variant A.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn polar_stereographic_variant_a(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Polar Stereographic Variant B.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn polar_stereographic_variant_b(
        properties: ObjectProperties,
        latitude_standard_parallel: Measure,
        longitude_of_origin: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B,
            vec![
                latitude_standard_parallel,
                longitude_of_origin,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Robinson.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn robinson(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Robinson",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Sinusoidal.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn sinusoidal(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Sinusoidal",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Stereographic.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn stereographic(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        scale: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Stereographic",
            vec![
                center_lat,
                center_long,
                scale,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Van Der Grinten.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn van_der_grinten(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Van Der Grinten",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Wagner I.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_i(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner I",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Wagner Ii.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_ii(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner II",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Wagner Iii.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_iii(
        properties: ObjectProperties,
        latitude_true_scale: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner III",
            vec![
                latitude_true_scale,
                center_long,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Wagner Iv.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_iv(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner IV",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Wagner V.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_v(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner V",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Wagner Vi.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_vi(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner VI",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Wagner Vii.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn wagner_vii(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Wagner VII",
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Quadrilateralized Spherical Cube.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn quadrilateralized_spherical_cube(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Quadrilateralized Spherical Cube",
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates a Spherical Cross Track Height.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn spherical_cross_track_height(
        properties: ObjectProperties,
        peg_point_lat: Measure,
        peg_point_long: Measure,
        peg_point_heading: Measure,
        peg_point_height: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Spherical Cross-Track Height",
            vec![
                peg_point_lat,
                peg_point_long,
                peg_point_heading,
                peg_point_height,
            ],
        )
    }

    /// Creates a Equal Earth.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn equal_earth(
        properties: ObjectProperties,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_EQUAL_EARTH,
            vec![center_long, false_easting, false_northing],
        )
    }

    /// Creates a Vertical Perspective.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn vertical_perspective(
        properties: ObjectProperties,
        topo_origin_lat: Measure,
        topo_origin_long: Measure,
        topo_origin_height: Measure,
        view_point_height: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_method_code(
            properties,
            codes::METHOD_VERTICAL_PERSPECTIVE,
            vec![
                topo_origin_lat,
                topo_origin_long,
                topo_origin_height,
                view_point_height,
                false_easting,
                false_northing,
            ],
        )
    }

    /// Creates a Pole Rotation Grib Convention.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn pole_rotation_grib_convention(
        properties: ObjectProperties,
        south_pole_lat_in_unrotated_crs: Measure,
        south_pole_long_in_unrotated_crs: Measure,
        axis_rotation: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Pole rotation (GRIB convention)",
            vec![
                south_pole_lat_in_unrotated_crs,
                south_pole_long_in_unrotated_crs,
                axis_rotation,
            ],
        )
    }

    /// Creates a Pole Rotation Net Cdfcf Convention.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn pole_rotation_net_cdfcf_convention(
        properties: ObjectProperties,
        grid_north_pole_latitude: Measure,
        grid_north_pole_longitude: Measure,
        north_pole_grid_longitude: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Pole rotation (netCDF CF convention)",
            vec![
                grid_north_pole_latitude,
                grid_north_pole_longitude,
                north_pole_grid_longitude,
            ],
        )
    }

    /// Creates a Gnomonic conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn gnomonic(
        properties: ObjectProperties,
        center_lat: Measure,
        center_long: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "Gnomonic",
            vec![center_lat, center_long, false_easting, false_northing],
        )
    }

    /// Creates an International Map of the World Polyconic conversion.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn international_map_world_polyconic(
        properties: ObjectProperties,
        center_long: Measure,
        latitude_first_point: Measure,
        latitude_second_point: Measure,
        false_easting: Measure,
        false_northing: Measure,
    ) -> Result<Self, CoreError> {
        Self::from_wkt2_method(
            properties,
            "International Map of the World Polyconic",
            vec![
                center_long,
                latitude_first_point,
                latitude_second_point,
                false_easting,
                false_northing,
            ],
        )
    }
}
