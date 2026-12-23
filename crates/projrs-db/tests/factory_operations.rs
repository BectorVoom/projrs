// Upstream: PROJ/test/unit/test_factory.cpp

//! The operations of the database, as upstream builds them.

#![allow(clippy::unwrap_used, clippy::panic)]

mod operation_helpers;
mod proj_db;

use operation_helpers::{build, concatenated, file, numbers, transformation, wkt};
use proj_db::catalogs;
use projrs_core::catalog::CatalogError;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

const WKT_6276: &str = r#"COORDINATEOPERATION["ITRF2008 to GDA94 (1)",
    VERSION["GA-Aus 2010"],
    SOURCECRS[
        GEODCRS["ITRF2008",
            DYNAMIC[
                FRAMEEPOCH[2005]],
            DATUM["International Terrestrial Reference Frame 2008",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[Cartesian,3],
                AXIS["(X)",geocentricX,
                    ORDER[1],
                    LENGTHUNIT["metre",1]],
                AXIS["(Y)",geocentricY,
                    ORDER[2],
                    LENGTHUNIT["metre",1]],
                AXIS["(Z)",geocentricZ,
                    ORDER[3],
                    LENGTHUNIT["metre",1]],
            ID["EPSG",5332]]],
    TARGETCRS[
        GEODCRS["GDA94",
            DATUM["Geocentric Datum of Australia 1994",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[Cartesian,3],
                AXIS["(X)",geocentricX,
                    ORDER[1],
                    LENGTHUNIT["metre",1]],
                AXIS["(Y)",geocentricY,
                    ORDER[2],
                    LENGTHUNIT["metre",1]],
                AXIS["(Z)",geocentricZ,
                    ORDER[3],
                    LENGTHUNIT["metre",1]],
            ID["EPSG",4938]]],
    METHOD["Time-dependent Coordinate Frame rotation (geocen)",
        ID["EPSG",1056]],
    PARAMETER["X-axis translation",-84.68,
        LENGTHUNIT["millimetre",0.001],
        ID["EPSG",8605]],
    PARAMETER["Y-axis translation",-19.42,
        LENGTHUNIT["millimetre",0.001],
        ID["EPSG",8606]],
    PARAMETER["Z-axis translation",32.01,
        LENGTHUNIT["millimetre",0.001],
        ID["EPSG",8607]],
    PARAMETER["X-axis rotation",-0.4254,
        ANGLEUNIT["milliarc-second",4.84813681109536E-09],
        ID["EPSG",8608]],
    PARAMETER["Y-axis rotation",2.2578,
        ANGLEUNIT["milliarc-second",4.84813681109536E-09],
        ID["EPSG",8609]],
    PARAMETER["Z-axis rotation",2.4015,
        ANGLEUNIT["milliarc-second",4.84813681109536E-09],
        ID["EPSG",8610]],
    PARAMETER["Scale difference",9.71,
        SCALEUNIT["parts per billion",1E-09],
        ID["EPSG",8611]],
    PARAMETER["Rate of change of X-axis translation",1.42,
        LENGTHUNIT["millimetres per year",3.16887651727315E-11],
        ID["EPSG",1040]],
    PARAMETER["Rate of change of Y-axis translation",1.34,
        LENGTHUNIT["millimetres per year",3.16887651727315E-11],
        ID["EPSG",1041]],
    PARAMETER["Rate of change of Z-axis translation",0.9,
        LENGTHUNIT["millimetres per year",3.16887651727315E-11],
        ID["EPSG",1042]],
    PARAMETER["Rate of change of X-axis rotation",1.5461,
        ANGLEUNIT["milliarc-seconds per year",1.53631468932076E-16],
        ID["EPSG",1043]],
    PARAMETER["Rate of change of Y-axis rotation",1.182,
        ANGLEUNIT["milliarc-seconds per year",1.53631468932076E-16],
        ID["EPSG",1044]],
    PARAMETER["Rate of change of Z-axis rotation",1.1551,
        ANGLEUNIT["milliarc-seconds per year",1.53631468932076E-16],
        ID["EPSG",1045]],
    PARAMETER["Rate of change of Scale difference",0.109,
        SCALEUNIT["parts per billion per year",3.16887651727315E-17],
        ID["EPSG",1046]],
    PARAMETER["Parameter reference epoch",1994,
        TIMEUNIT["year",31556925.445],
        ID["EPSG",1047]],
    OPERATIONACCURACY[0.03],
    USAGE[
        SCOPE["Geodesy."],
        AREA["Australia - onshore and offshore to 200 nautical mile EEZ boundary. Includes Lord Howe Island, Ashmore and Cartier Islands."],
        BBOX[-47.2,109.23,-8.88,163.2]],
    ID["EPSG",6276],
    REMARK["RMS residuals 5mm north, 8mm east and 28mm vertical, maximum residuals 10mm north, 13mm east and 51mm vertical. Scale difference in ppb and scale difference rate in ppb/yr where 1/billion = 1E-9 or nm/m."]]"#;

const WKT_1295: &str = r#"COORDINATEOPERATION["RGNC91-93 to NEA74 Noumea (4)",
    VERSION["ESRI-Ncl 0.05m"],
    SOURCECRS[
        GEOGCRS["RGNC91-93",
            DATUM["Reseau Geodesique de Nouvelle Caledonie 91-93",
                ELLIPSOID["GRS 1980",6378137,298.257222101,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[ellipsoidal,2],
                AXIS["geodetic latitude (Lat)",north,
                    ORDER[1],
                    ANGLEUNIT["degree",0.0174532925199433]],
                AXIS["geodetic longitude (Lon)",east,
                    ORDER[2],
                    ANGLEUNIT["degree",0.0174532925199433]],
            ID["EPSG",4749]]],
    TARGETCRS[
        GEOGCRS["NEA74 Noumea",
            DATUM["NEA74 Noumea",
                ELLIPSOID["International 1924",6378388,297,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[ellipsoidal,2],
                AXIS["geodetic latitude (Lat)",north,
                    ORDER[1],
                    ANGLEUNIT["degree",0.0174532925199433]],
                AXIS["geodetic longitude (Lon)",east,
                    ORDER[2],
                    ANGLEUNIT["degree",0.0174532925199433]],
            ID["EPSG",4644]]],
    METHOD["NTv2",
        ID["EPSG",9615]],
    PARAMETERFILE["Latitude and longitude difference file","RGNC1991_NEA74Noumea.gsb"],
    OPERATIONACCURACY[0.05],
    USAGE[
        SCOPE["Geodesy."],
        AREA["New Caledonia - Grande Terre - Noumea district."],
        BBOX[-22.37,166.35,-22.19,166.54]],
    ID["EPSG",1295],
    REMARK["Emulation using NTv2 method of tfm NEA74 Noumea to RGNC91-93 (3) (code 9328). Note reversal of sign of parameter values in grid file."]]"#;

const WKT_1884: &str = r#"COORDINATEOPERATION["S-JTSK (Ferro) to S-JTSK (1)",
    VERSION["EPSG-Cze"],
    SOURCECRS[
        GEOGCRS["S-JTSK (Ferro)",
            DATUM["System of the Unified Trigonometrical Cadastral Network (Ferro)",
                ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Ferro",-17.6666666666667,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[ellipsoidal,2],
                AXIS["geodetic latitude (Lat)",north,
                    ORDER[1],
                    ANGLEUNIT["degree",0.0174532925199433]],
                AXIS["geodetic longitude (Lon)",east,
                    ORDER[2],
                    ANGLEUNIT["degree",0.0174532925199433]],
            ID["EPSG",4818]]],
    TARGETCRS[
        GEOGCRS["S-JTSK",
            DATUM["System of the Unified Trigonometrical Cadastral Network",
                ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                    LENGTHUNIT["metre",1]]],
            PRIMEM["Greenwich",0,
                ANGLEUNIT["degree",0.0174532925199433]],
            CS[ellipsoidal,2],
                AXIS["geodetic latitude (Lat)",north,
                    ORDER[1],
                    ANGLEUNIT["degree",0.0174532925199433]],
                AXIS["geodetic longitude (Lon)",east,
                    ORDER[2],
                    ANGLEUNIT["degree",0.0174532925199433]],
            ID["EPSG",4156]]],
    METHOD["Longitude rotation",
        ID["EPSG",9601]],
    PARAMETER["Longitude offset",-17.6666666666667,
        ANGLEUNIT["degree",0.0174532925199433],
        ID["EPSG",8602]],
    OPERATIONACCURACY[0.0],
    USAGE[
        SCOPE["Change of prime meridian."],
        AREA["Czechia; Slovakia."],
        BBOX[47.73,12.09,51.06,22.56]],
    ID["EPSG",1884]]"#;

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_3
// Partial: the PROJ string (line 913) is a text format of Phase 2; the data in it is checked.
#[test]
fn helmert_3() {
    for catalog in catalogs() {
        assert!(matches!(
            catalog.coordinate_operation("EPSG", "-1", false),
            Err(CatalogError::NotFound { .. })
        ));
        let operation = transformation(build(&catalog, "1113"));
        assert_eq!(
            numbers(&operation, &[8605, 8606, 8607]),
            [-143.0, -90.0, -294.0]
        );
        assert_eq!(operation.values().len(), 3);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_7_CF
// Partial: the PROJ string (line 928) is a text format of Phase 2; the data in it is checked.
#[test]
fn helmert_7_cf() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "7676"));
        assert_eq!(operation.method().epsg_code(), Some(9607));
        assert_eq!(
            numbers(&operation, &[8605, 8606, 8607, 8608, 8609, 8610, 8611]),
            [
                577.88891, 165.22205, 391.18289, -4.9145, 0.94729, 13.05098, 7.78664
            ]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_7_PV
// Partial: the PROJ string (line 943) is a text format of Phase 2; the data in it is checked.
#[test]
fn helmert_7_pv() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "1074"));
        assert_eq!(operation.method().epsg_code(), Some(9606));
        assert_eq!(
            numbers(&operation, &[8605, 8606, 8607, 8608, 8609, 8610, 8611]),
            [-275.7224, 94.7824, 340.8944, -8.001, -4.42, -11.821, 1.0]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_7_PV_geog3D_IGNF
// Partial: the PROJ string of the inverse (line 965) is a text format of Phase 2.
#[test]
fn helmert_of_ignf() {
    for catalog in catalogs() {
        let operation = transformation(
            catalog
                .coordinate_operation("IGNF", "TSG1004_TAHAAGEO_TO_RGPFGEO", false)
                .unwrap(),
        );
        assert_eq!(
            operation.method().properties().name(),
            "Position Vector transformation (geog3D domain)"
        );
        assert_eq!(operation.method().epsg_code(), Some(1037));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_8_CF
#[test]
fn helmert_with_an_epoch() {
    for catalog in catalogs() {
        let written = wkt(&transformation(build(&catalog, "7702")));
        let expected = "    PARAMETER[\"Transformation reference epoch\",2002,\n        \
                        TIMEUNIT[\"year\",31556925.445],\n        ID[\"EPSG\",1049]],\n";
        assert!(written.contains(expected), "{written}");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_15_CF
#[test]
fn helmert_15() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "6276"));
        assert_eq!(wkt(&operation), WKT_6276);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_15_PV
// Partial: the PROJ string (line 1111) is a text format of Phase 2; the data in it is checked. The values here are in the units of the table.
#[test]
fn helmert_15_pv() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "8069"));
        assert_eq!(operation.method().epsg_code(), Some(1053));
        let codes = [8605, 8606, 8607, 8608, 8609, 8610, 8611];
        assert_eq!(
            numbers(&operation, &codes),
            [-25.4, 0.5, 154.8, -0.1, 0.0, -0.26, -11.29]
        );
        let codes = [1040, 1041, 1042, 1043, 1044, 1045, 1046, 1047];
        assert_eq!(
            numbers(&operation, &codes),
            [-0.1, 0.5, 3.3, 0.0, 0.0, -0.02, -0.12, 2010.0]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_helmert_15_PV_rounding_of_drz
// Partial: the PROJ string (line 1122) is a text format of Phase 2; the data in it is checked. The rounding is part of the writer.
#[test]
fn helmert_15_rounding() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "7932"));
        assert_eq!(
            numbers(&operation, &[1043, 1044, 1045, 1047]),
            [0.11, 0.57, -0.71, 1989.0]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_CF_full_matrix_geog3D
// Partial: the PROJ string (line 1137) is a text format of Phase 2; the data in it is checked.
#[test]
fn helmert_full_matrix() {
    for catalog in catalogs() {
        // The code is of a concatenated operation. The matrix is in its first
        // step, which is used backwards.
        let chain = concatenated(build(&catalog, "10675"));
        let [CoordinateOperation::Inverse(first), _] = chain.operations() else {
            panic!("not an inverse step");
        };
        let operation = transformation((**first).clone());
        assert_eq!(operation.method().epsg_code(), Some(1140));
        assert_eq!(
            numbers(&operation, &[8605, 8606, 8607, 8608, 8609, 8610, 8611]),
            [
                1138.7432,
                -2064.4761,
                110.7016,
                -214.615206,
                479.360036,
                -164.703951,
                -402.32073
            ]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_molodensky_badekas_PV
// Partial: validateParameters (line 1157) is not ported. The PROJ string (line 1159) is
//  a text format of Phase 2; the data in it is checked.
#[test]
fn molodensky_badekas() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "1066"));
        assert_eq!(
            numbers(&operation, &[8617, 8618, 8667]),
            [3903453.148, 368135.313, 5012970.306]
        );
        assert_eq!(
            numbers(&operation, &[8605, 8606, 8607]),
            [593.032, 26.0, 478.741]
        );
        assert_eq!(operation.values().len(), 10);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_grid_transformation_one_parameter
#[test]
fn grid_of_one_file() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "1295"));
        assert_eq!(wkt(&operation), WKT_1295);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_grid_transformation_two_parameter
#[test]
fn grid_of_two_files() {
    for catalog in catalogs() {
        let written = wkt(&transformation(build(&catalog, "15864")));
        let expected = "    PARAMETERFILE[\"Latitude difference file\",\"alaska.las\"],\n    \
                        PARAMETERFILE[\"Longitude difference file\",\"alaska.los\"],\n";
        assert!(written.contains(expected), "{written}");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_other_transformation
#[test]
fn other_transformation() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "1884"));
        assert_eq!(wkt(&operation), WKT_1884);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_affine_parametric_transform
// Partial: the PROJ string (line 1326) is a text format of Phase 2; the data in it is checked.
#[test]
fn affine() {
    for catalog in catalogs() {
        let operation = transformation(build(&catalog, "10087"));
        assert_eq!(operation.method().epsg_code(), Some(9624));
        assert_eq!(
            numbers(&operation, &[8623, 8624, 8625, 8639, 8640, 8641]),
            [
                82357.457,
                0.304794369,
                0.000015417425,
                28091.324,
                -0.000015417425,
                0.304794369
            ]
        );
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_10566_issue_4212
// Partial: the PROJ string (line 1337) is a text format of Phase 2; the data in it is checked.
#[test]
fn grid_with_the_name_of_proj() {
    for catalog in catalogs() {
        let operation =
            transformation(catalog.coordinate_operation("EPSG", "10566", true).unwrap());
        assert_eq!(file(&operation, 8732), "dk_sdfi_gllmsl_2022.tif");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createConversion_from_other_transformation
#[test]
fn conversion_from_other_transformation() {
    for catalog in catalogs() {
        let operation = build(&catalog, "7984");
        assert!(matches!(operation, CoordinateOperation::Conversion(_)));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_conversion
#[test]
fn conversion_by_operation_code() {
    for catalog in catalogs() {
        let operation = build(&catalog, "16031");
        assert!(matches!(operation, CoordinateOperation::Conversion(_)));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createCoordinateOperation_point_motion_operation
// Partial: upstream's WKT and PROJ strings name another method and grid file
// than this database; the writer output round-trips here.
#[test]
fn point_motion() {
    for catalog in catalogs() {
        let CoordinateOperation::PointMotion(motion) = build(&catalog, "9483") else {
            panic!("not a point motion");
        };
        assert_eq!(motion.properties().name(), "Canada velocity grid v7");
        assert_eq!(motion.version(), Some("NRC-Can cvg7.0"));
        assert_eq!(motion.source_crs().properties().name(), "NAD83(CSRS)v7");
        assert_eq!(motion.source_crs().properties().epsg_code(), Some(8254));
        assert_eq!(motion.source_crs(), motion.target_crs());
        assert_eq!(motion.method().epsg_code(), Some(1141));
        assert_eq!(file(&motion, 1050), "NAD83v70VG.gvb");
        assert_eq!(motion.accuracies()[0].value(), "0.01");
        let text = CoordinateOperation::PointMotion(motion.clone())
            .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
            .unwrap();
        assert!(text.starts_with("POINTMOTIONOPERATION[\"Canada velocity grid v7\""));
        let WktObject::PointMotion(back) = WktReader::new().read(&text).unwrap().value else {
            panic!("no round trip");
        };
        assert_eq!(back.properties().name(), "Canada velocity grid v7");
        assert_eq!(back.method().epsg_code(), Some(1141));
        assert_eq!(back.source_crs(), back.target_crs());
    }
}
