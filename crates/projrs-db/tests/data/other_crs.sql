-- Upstream: PROJ/test/unit/test_factory.cpp FactoryWithTmpDatabase.AuthorityFactory_test_with_fake_EPSG_and_OTHER_database
INSERT INTO geodetic_crs VALUES('OTHER','OTHER_4326','WGS 84',NULL,'geographic 2D','EPSG','6422','EPSG','6326',NULL,0);
INSERT INTO usage VALUES('OTHER','geodetic_crs_OTHER_4326_usage','geodetic_crs','OTHER','OTHER_4326','EPSG','1262','EPSG','1024');
INSERT INTO projected_crs VALUES('OTHER','OTHER_32631','my WGS 84 / UTM zone 31N',NULL,'EPSG','4400','OTHER','OTHER_4326','EPSG','16031',NULL,0);
INSERT INTO usage VALUES('OTHER','projected_crs_OTHER_32631_usage','projected_crs','OTHER','OTHER_32631','EPSG','2060','EPSG','1024');
