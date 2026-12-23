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

/// `Latitude of projection centre`.
pub const PARAMETER_LATITUDE_PROJECTION_CENTRE: i32 = 8811;

/// `Longitude of projection centre`.
pub const PARAMETER_LONGITUDE_PROJECTION_CENTRE: i32 = 8812;

/// `Scale factor at projection centre`.
pub const PARAMETER_SCALE_FACTOR_PROJECTION_CENTRE: i32 = 8815;

/// `Easting at projection centre`.
pub const PARAMETER_EASTING_PROJECTION_CENTRE: i32 = 8816;

/// `Northing at projection centre`.
pub const PARAMETER_NORTHING_PROJECTION_CENTRE: i32 = 8817;

/// `Co-latitude of cone axis`.
pub const PARAMETER_COLATITUDE_CONE_AXIS: i32 = 1036;

/// `Latitude of pseudo standard parallel`.
pub const PARAMETER_LATITUDE_PSEUDO_STANDARD_PARALLEL: i32 = 8818;

/// `Scale factor on pseudo standard parallel`.
pub const PARAMETER_SCALE_FACTOR_PSEUDO_STANDARD_PARALLEL: i32 = 8819;

/// `Latitude of topographic origin`.
pub const PARAMETER_LATITUDE_TOPOGRAPHIC_ORIGIN: i32 = 8834;

/// `Longitude of topographic origin`.
pub const PARAMETER_LONGITUDE_TOPOGRAPHIC_ORIGIN: i32 = 8835;

/// `Ellipsoidal height of topographic origin`.
pub const PARAMETER_ELLIPSOIDAL_HEIGHT_TOPOCENTRIC_ORIGIN: i32 = 8836;

/// `Unit conversion scalar`.
pub const PARAMETER_UNIT_CONVERSION_SCALAR: i32 = 1051;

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

/// `Ordinate 1 of evaluation point in target CRS`.
pub const PARAMETER_ORDINATE_1_EVAL_POINT_TARGET_CRS: i32 = 8621;

/// `Ordinate 2 of evaluation point in target CRS`.
pub const PARAMETER_ORDINATE_2_EVAL_POINT_TARGET_CRS: i32 = 8622;

/// `A0`.
pub const PARAMETER_A0: i32 = 8623;

/// `A1`.
pub const PARAMETER_A1: i32 = 8624;

/// `A2`.
pub const PARAMETER_A2: i32 = 8625;

/// `B0`.
pub const PARAMETER_B0: i32 = 8639;

/// `B1`.
pub const PARAMETER_B1: i32 = 8640;

/// `B2`.
pub const PARAMETER_B2: i32 = 8641;

/// `Bin grid origin I`.
pub const PARAMETER_BIN_GRID_ORIGIN_I: i32 = 8733;

/// `Bin grid origin J`.
pub const PARAMETER_BIN_GRID_ORIGIN_J: i32 = 8734;

/// `Bin grid origin Easting`.
pub const PARAMETER_BIN_GRID_ORIGIN_EASTING: i32 = 8735;

/// `Bin grid origin Northing`.
pub const PARAMETER_BIN_GRID_ORIGIN_NORTHING: i32 = 8736;

/// `Scale factor of bin grid`.
pub const PARAMETER_SCALE_FACTOR_OF_BIN_GRID: i32 = 8737;

/// `Bin width on I-axis`.
pub const PARAMETER_BIN_WIDTH_ON_I_AXIS: i32 = 8738;

/// `Bin width on J-axis`.
pub const PARAMETER_BIN_WIDTH_ON_J_AXIS: i32 = 8739;

/// `Map grid bearing of bin grid J-axis`.
pub const PARAMETER_MAP_GRID_BEARING_OF_BIN_GRID_J_AXIS: i32 = 8740;

/// `Bin node increment on I-axis`.
pub const PARAMETER_BIN_NODE_INCREMENT_ON_I_AXIS: i32 = 8741;

/// `Bin node increment on J-axis`.
pub const PARAMETER_BIN_NODE_INCREMENT_ON_J_AXIS: i32 = 8742;

/// `Scale factor for source CRS axes`.
pub const PARAMETER_SCALE_FACTOR_FOR_SOURCE_CRS_AXES: i32 = 1061;

/// `Rotation angle of source CRS axes`.
pub const PARAMETER_ROTATION_ANGLE_OF_SOURCE_CRS_AXES: i32 = 8614;

/// `Geocentric X of topocentric origin`.
pub const PARAMETER_GEOCENTRIC_X_TOPOCENTRIC_ORIGIN: i32 = 8837;

/// `Geocentric Y of topocentric origin`.
pub const PARAMETER_GEOCENTRIC_Y_TOPOCENTRIC_ORIGIN: i32 = 8838;

/// `Geocentric Z of topocentric origin`.
pub const PARAMETER_GEOCENTRIC_Z_TOPOCENTRIC_ORIGIN: i32 = 8839;

/// `Latitude and longitude difference file`.
pub const PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE: i32 = 8656;

/// `Mercator (Spherical)`.
pub const METHOD_MERCATOR_SPHERICAL: i32 = 1026;

/// `Popular Visualisation Pseudo Mercator`.
pub const METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR: i32 = 1024;

/// `Vertical Perspective`.
pub const METHOD_VERTICAL_PERSPECTIVE: i32 = 9838;

/// `Equal Earth`.
pub const METHOD_EQUAL_EARTH: i32 = 1078;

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

/// `American Polyconic`.
pub const METHOD_AMERICAN_POLYCONIC: i32 = 9818;

/// `New Zealand Map Grid`.
pub const METHOD_NZMG: i32 = 9811;

/// `Oblique Stereographic`.
pub const METHOD_OBLIQUE_STEREOGRAPHIC: i32 = 9809;

/// `Orthographic`.
pub const METHOD_ORTHOGRAPHIC: i32 = 9840;

/// `Krovak`.
pub const METHOD_KROVAK: i32 = 9819;

/// `Albers Equal Area`.
pub const METHOD_ALBERS_EQUAL_AREA: i32 = 9822;

/// `Guam Projection`.
pub const METHOD_GUAM_PROJECTION: i32 = 9831;

/// `Bonne`.
pub const METHOD_BONNE: i32 = 9827;

/// `Lambert Conic Conformal (2SP Belgium)`.
pub const METHOD_LAMBERT_CONIC_CONFORMAL_2SP_BELGIUM: i32 = 9803;

/// `Krovak (North Orientated)`.
pub const METHOD_KROVAK_NORTH_ORIENTED: i32 = 1041;

/// `Krovak Modified`.
pub const METHOD_KROVAK_MODIFIED: i32 = 1042;

/// `Krovak Modified (North Orientated)`.
pub const METHOD_KROVAK_MODIFIED_NORTH_ORIENTED: i32 = 1043;

/// `Geographic/topocentric conversions`.
pub const METHOD_GEOGRAPHIC_TOPOCENTRIC: i32 = 9837;

/// `Geocentric/topocentric conversions`.
pub const METHOD_GEOCENTRIC_TOPOCENTRIC: i32 = 9836;

/// `Geographic/geocentric conversions`.
pub const METHOD_GEOGRAPHIC_GEOCENTRIC: i32 = 9602;

/// `Lambert Conic Conformal (1SP variant B)`.
pub const METHOD_LAMBERT_CONIC_CONFORMAL_1SP_VARIANT_B: i32 = 1102;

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

/// `Affine parametric transformation`.
pub const METHOD_AFFINE_PARAMETRIC_TRANSFORMATION: i32 = 9624;

/// `Similarity transformation`.
pub const METHOD_SIMILARITY_TRANSFORMATION: i32 = 9621;

/// `P6 I=J+90 seismic bin grid coordinate operation`.
pub const METHOD_SEISMIC_BIN_GRID_I_EQ_J_PLUS_90: i32 = 9666;

/// `P6 I=J-90 seismic bin grid coordinate operation`.
pub const METHOD_SEISMIC_BIN_GRID_I_EQ_J_MINUS_90: i32 = 1049;

/// `Axis Order Reversal (2D)`.
pub const METHOD_AXIS_ORDER_REVERSAL_2D: i32 = 9843;

/// `Axis Order Reversal (3D)`.
pub const METHOD_AXIS_ORDER_REVERSAL_3D: i32 = 9844;

/// `Geographic2D offsets`.
pub const METHOD_GEOGRAPHIC2D_OFFSETS: i32 = 9619;

/// `Geographic2D with Height offsets`.
pub const METHOD_GEOGRAPHIC2D_WITH_HEIGHT_OFFSETS: i32 = 9618;

/// `Geographic3D offsets`.
pub const METHOD_GEOGRAPHIC3D_OFFSETS: i32 = 9660;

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

/// `Molodensky`.
pub const METHOD_MOLODENSKY: i32 = 9604;

/// `Abridged Molodensky`.
pub const METHOD_ABRIDGED_MOLODENSKY: i32 = 9605;

/// `VERTCON`.
pub const METHOD_VERTCON: i32 = 9658;

/// `Longitude rotation`.
pub const METHOD_LONGITUDE_ROTATION: i32 = 9601;

/// `Cartesian Grid Offsets`.
pub const METHOD_CARTESIAN_GRID_OFFSETS: i32 = 9656;

/// `Parameter reference epoch`.
pub const PARAMETER_REFERENCE_EPOCH: i32 = 1047;

/// `Vertical offset file`.
pub const PARAMETER_VERTICAL_OFFSET_FILE: i32 = 8732;

/// `Longitude offset`.
pub const PARAMETER_LONGITUDE_OFFSET: i32 = 8602;

/// `Easting offset`.
pub const PARAMETER_EASTING_OFFSET: i32 = 8728;

/// `Northing offset`.
pub const PARAMETER_NORTHING_OFFSET: i32 = 8729;

/// `Semi-major axis length difference`.
pub const PARAMETER_SEMI_MAJOR_AXIS_DIFFERENCE: i32 = 8654;

/// `Flattening difference`.
pub const PARAMETER_FLATTENING_DIFFERENCE: i32 = 8655;

/// `Point motion by grid (Canada NTv2_Vel)`.
pub const METHOD_POINT_MOTION_BY_GRID_CANADA_NTV2_VEL: i32 = 1070;

/// `Point motion (geog3D domain) using NEU velocity grid (NTv2_Vel)`.
pub const METHOD_POINT_MOTION_GEOG3D_NEU_NTV2_VEL: i32 = 1141;

/// `Point motion (geocen domain) using NEU velocity grid (Gravsoft)`.
pub const METHOD_POINT_MOTION_GEOCEN_NEU_GRAVSOFT: i32 = 1139;

/// `Point motion velocity grid file`.
pub const PARAMETER_POINT_MOTION_VELOCITY_GRID_FILE: i32 = 1050;

/// `Point motion velocity north grid file`.
pub const PARAMETER_POINT_MOTION_VELOCITY_NORTH_GRID_FILE: i32 = 1072;
