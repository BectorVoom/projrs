-- Upstream: PROJ/test/unit/test_factory.cpp FactoryWithTmpDatabase.custom_geodetic_crs
INSERT INTO geodetic_crs VALUES('TEST_NS','TEST','my name TEST',NULL,'geographic 2D',NULL,NULL,NULL,NULL,'+proj=longlat +a=2 +rf=300',0);
INSERT INTO geodetic_crs VALUES('TEST_NS','TEST_BOUND','my name TEST',NULL,'geographic 2D',NULL,NULL,NULL,NULL,'+proj=longlat +a=2 +rf=300 +towgs84=1,2,3',0);
INSERT INTO geodetic_crs VALUES('TEST_NS','TEST_GC','my name',NULL,'geocentric',NULL,NULL,NULL,NULL,'+proj=geocent +a=2 +rf=300',0);
INSERT INTO geodetic_crs VALUES('TEST_NS','TEST_REF_ANOTHER','my name TEST_REF_ANOTHER',NULL,'geographic 2D',NULL,NULL,NULL,NULL,'TEST_NS:TEST',0);
INSERT INTO geodetic_crs VALUES('TEST_NS','TEST_WRONG','my name',NULL,'geographic 2D',NULL,NULL,NULL,NULL,'+proj=merc',0);
INSERT INTO geodetic_crs VALUES('TEST_NS','TEST_RECURSIVE','my name',NULL,'geographic 2D',NULL,NULL,NULL,NULL,'TEST_NS:TEST_RECURSIVE',0);
