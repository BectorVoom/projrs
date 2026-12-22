-- Upstream: PROJ/test/unit/test_factory.cpp FactoryWithTmpDatabase.custom_projected_crs
INSERT INTO projected_crs VALUES('TEST_NS','TEST','custom_projected_crs',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'+proj=mbt_s +unused_flag',0);
INSERT INTO projected_crs VALUES('TEST_NS','TEST_BOUND','custom_projected_crs2',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'+proj=mbt_s +unused_flag +towgs84=1,2,3',0);
INSERT INTO projected_crs VALUES('TEST_NS','TEST_WRONG','custom_projected_crs3',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'+proj=longlat',0);
INSERT INTO projected_crs VALUES('TEST_NS','TEST_MERC','merc',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'+proj=merc +x_0=0 +R=1',0);
INSERT INTO projected_crs VALUES('TEST_NS','TEST_MERC2','merc2',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'+proj=merc +x_0=0 +ellps=GRS80',0);
INSERT INTO projected_crs VALUES('TEST_NS','TEST_WKT1_GDAL','WKT1_GDAL',NULL,NULL,NULL,NULL,NULL,NULL,NULL,'PROJCS["unknown",
    GEOGCS["unknown",
        DATUM["Unknown_based_on_WGS84_ellipsoid",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]]],
    PROJECTION["Mercator_1SP"],
    PARAMETER["central_meridian",0],
    PARAMETER["scale_factor",1],
    PARAMETER["false_easting",0],
    PARAMETER["false_northing",0],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH]]',0);
