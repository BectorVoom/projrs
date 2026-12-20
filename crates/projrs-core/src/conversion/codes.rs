// Upstream: PROJ/src/proj_constants.h

//! EPSG codes of the methods and parameters that the code needs by name.

/// `Transverse Mercator`.
pub const METHOD_TRANSVERSE_MERCATOR: i32 = 9807;

/// `Mercator (variant A)`.
pub const METHOD_MERCATOR_VARIANT_A: i32 = 9804;

/// `Mercator (variant B)`.
pub const METHOD_MERCATOR_VARIANT_B: i32 = 9805;

/// `Lambert Conic Conformal (1SP)`.
pub const METHOD_LAMBERT_CONIC_CONFORMAL_1SP: i32 = 9801;

/// `Lambert Conic Conformal (2SP)`.
pub const METHOD_LAMBERT_CONIC_CONFORMAL_2SP: i32 = 9802;

/// `Lambert Azimuthal Equal Area`.
pub const METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA: i32 = 9820;

/// `Lambert azimuthal equal area spherical`.
pub const METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA_SPHERICAL: i32 = 1027;

/// `Lambert Cylindrical Equal Area`.
pub const METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA: i32 = 9835;

/// `Lambert Cylindrical Equal Area (Spherical)`.
pub const METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA_SPHERICAL: i32 = 9834;

/// `Equidistant Cylindrical`.
pub const METHOD_EQUIDISTANT_CYLINDRICAL: i32 = 1028;

/// `Equidistant Cylindrical (Spherical)`.
pub const METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL: i32 = 1029;

/// `Geocentric translations (geocentric domain)`.
pub const METHOD_GEOCENTRIC_TRANSLATION_GEOCENTRIC: i32 = 1031;

/// `Geocentric translations (geog2D domain)`.
pub const METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_2D: i32 = 9603;

/// `Geocentric translations (geog3D domain)`.
pub const METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_3D: i32 = 1035;

/// `Position Vector transformation (geocentric domain)`.
pub const METHOD_POSITION_VECTOR_GEOCENTRIC: i32 = 1033;

/// `Position Vector transformation (geog2D domain)`.
pub const METHOD_POSITION_VECTOR_GEOGRAPHIC_2D: i32 = 9606;

/// `Position Vector transformation (geog3D domain)`.
pub const METHOD_POSITION_VECTOR_GEOGRAPHIC_3D: i32 = 1037;

/// `Coordinate Frame rotation (geocentric domain)`.
pub const METHOD_COORDINATE_FRAME_GEOCENTRIC: i32 = 1032;

/// `Coordinate Frame rotation (geog2D domain)`.
pub const METHOD_COORDINATE_FRAME_GEOGRAPHIC_2D: i32 = 9607;

/// `Ellipsoid scaling factor`.
pub const METHOD_COORDINATE_FRAME_GEOGRAPHIC_3D: i32 = 1038;

/// `Coordinate Frame rotation full matrix (geocen)`.
pub const METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOCENTRIC: i32 = 1132;

/// `Coordinate Frame rotation full matrix (geog2D)`.
pub const METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOGRAPHIC_2D: i32 = 1133;

/// `Coordinate Frame rotation full matrix (geog3D)`.
pub const METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOGRAPHIC_3D: i32 = 1140;

/// `Coordinate Frame rotation (geog3D to compound)`.
pub const METHOD_COORDINATE_FRAME_GEOG3D_TO_COMPOUND: i32 = 1149;

/// `NTv2`.
pub const METHOD_NTV2: i32 = 9615;

/// `Latitude of natural origin`.
pub const PARAMETER_LATITUDE_OF_NATURAL_ORIGIN: i32 = 8801;

/// `Longitude of natural origin`.
pub const PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN: i32 = 8802;

/// `Longitude of origin`.
pub const PARAMETER_LONGITUDE_OF_ORIGIN: i32 = 8833;

/// `Scale factor at natural origin`.
pub const PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN: i32 = 8805;

/// `False easting`.
pub const PARAMETER_FALSE_EASTING: i32 = 8806;

/// `False northing`.
pub const PARAMETER_FALSE_NORTHING: i32 = 8807;

/// `Latitude of false origin`.
pub const PARAMETER_LATITUDE_FALSE_ORIGIN: i32 = 8821;

/// `Longitude of false origin`.
pub const PARAMETER_LONGITUDE_FALSE_ORIGIN: i32 = 8822;

/// `Easting at false origin`.
pub const PARAMETER_EASTING_FALSE_ORIGIN: i32 = 8826;

/// `Northing at false origin`.
pub const PARAMETER_NORTHING_FALSE_ORIGIN: i32 = 8827;

/// `Latitude of 1st standard parallel`.
pub const PARAMETER_LATITUDE_1ST_STD_PARALLEL: i32 = 8823;

/// `Latitude of 2nd standard parallel`.
pub const PARAMETER_LATITUDE_2ND_STD_PARALLEL: i32 = 8824;

/// `Azimuth at projection centre`.
pub const PARAMETER_AZIMUTH_PROJECTION_CENTRE: i32 = 8813;

/// `Angle from Rectified to Skew Grid`.
pub const PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID: i32 = 8814;

/// `X-axis translation`.
pub const PARAMETER_X_AXIS_TRANSLATION: i32 = 8605;

/// `Y-axis translation`.
pub const PARAMETER_Y_AXIS_TRANSLATION: i32 = 8606;

/// `Z-axis translation`.
pub const PARAMETER_Z_AXIS_TRANSLATION: i32 = 8607;

/// `X-axis rotation`.
pub const PARAMETER_X_AXIS_ROTATION: i32 = 8608;

/// `Y-axis rotation`.
pub const PARAMETER_Y_AXIS_ROTATION: i32 = 8609;

/// `Z-axis rotation`.
pub const PARAMETER_Z_AXIS_ROTATION: i32 = 8610;

/// `Scale difference`.
pub const PARAMETER_SCALE_DIFFERENCE: i32 = 8611;

/// `Latitude and longitude difference file`.
pub const PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE: i32 = 8656;

/// `Mercator (Spherical)`.
pub const METHOD_MERCATOR_SPHERICAL: i32 = 1026;

/// `Popular Visualisation Pseudo Mercator`.
pub const METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR: i32 = 1024;

/// `Vertical Perspective`.
pub const METHOD_VERTICAL_PERSPECTIVE: i32 = 9838;

/// `Transverse Mercator (South Orientated)`.
pub const METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED: i32 = 9808;

/// `Hotine Oblique Mercator (variant A)`.
pub const METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A: i32 = 9812;

/// `Hotine Oblique Mercator (variant B)`.
pub const METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B: i32 = 9815;

/// `Polar Stereographic (variant A)`.
pub const METHOD_POLAR_STEREOGRAPHIC_VARIANT_A: i32 = 9810;

/// `Polar Stereographic (variant B)`.
pub const METHOD_POLAR_STEREOGRAPHIC_VARIANT_B: i32 = 9829;

/// `Krovak`.
pub const METHOD_KROVAK: i32 = 9819;

/// `Krovak (North Orientated)`.
pub const METHOD_KROVAK_NORTH_ORIENTED: i32 = 1041;

/// `Lambert Conic Conformal (2SP Michigan)`.
pub const METHOD_LAMBERT_CONIC_CONFORMAL_2SP_MICHIGAN: i32 = 1051;

/// `NADCON`.
pub const METHOD_NADCON: i32 = 9613;

/// `Vertical Offset and Slope`.
pub const METHOD_VERTICAL_OFFSET_AND_SLOPE: i32 = 1046;

/// `Change of Vertical Unit`.
pub const METHOD_CHANGE_VERTICAL_UNIT: i32 = 1069;

/// `Change of Vertical Unit`.
pub const METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR: i32 = 1104;

/// `Height Depth Reversal`.
pub const METHOD_HEIGHT_DEPTH_REVERSAL: i32 = 1068;

/// `Time-dependent Position Vector tfm (geocentric)`.
pub const METHOD_TIME_DEPENDENT_POSITION_VECTOR_GEOCENTRIC: i32 = 1053;

/// `Time-dependent Coordinate Frame rotation  geocen)`.
pub const METHOD_TIME_DEPENDENT_COORDINATE_FRAME_GEOCENTRIC: i32 = 1056;

/// `Latitude of standard parallel`.
pub const PARAMETER_LATITUDE_STD_PARALLEL: i32 = 8832;

/// `Geoid (height correction) model file`.
pub const PARAMETER_GEOID_CORRECTION_FILENAME: i32 = 8666;

/// `Latitude difference file`.
pub const PARAMETER_LATITUDE_DIFFERENCE_FILE: i32 = 8657;

/// `Longitude difference file`.
pub const PARAMETER_LONGITUDE_DIFFERENCE_FILE: i32 = 8658;

/// `EPSG code for Interpolation CRS`.
pub const PARAMETER_EPSG_CODE_FOR_INTERPOLATION_CRS: i32 = 1048;

/// `EPSG code for Horizontal CRS`.
pub const PARAMETER_EPSG_CODE_FOR_HORIZONTAL_CRS: i32 = 1037;
