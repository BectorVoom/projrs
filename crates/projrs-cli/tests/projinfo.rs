// Upstream: PROJ/test/cli/test_projinfo.sh
// Upstream: PROJ/test/cli/test_projinfo_out.dist

//! Runs `projinfo` as upstream's shell test does, and with options that
//! upstream's YAML file does not have.

#![allow(clippy::unwrap_used)]

mod data_directory;

use std::fs;
use std::path::Path;
use std::process::Command;

use data_directory::data_directory;

/// What the program wrote and returned.
struct Run {
    code: Option<i32>,
    output: String,
    errors: String,
}

fn projinfo(arguments: &[&str], environment: &[(&str, &str)], folder: &Path) -> Run {
    let result = Command::new(env!("CARGO_BIN_EXE_projinfo"))
        .args(arguments)
        .current_dir(folder)
        .env_clear()
        // Windows needs a few of its own variables to start a program.
        .envs(std::env::vars().filter(|(name, _)| cfg!(windows) && !name.starts_with("PROJ")))
        .env("PROJ_DATA", data_directory("projinfo_cases"))
        .env("PROJ_USER_WRITABLE_DIRECTORY", folder)
        .envs(environment.iter().copied())
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
    Run {
        code: result.status.code(),
        output: text(result.stdout),
        errors: text(result.stderr),
    }
}

#[test]
fn an_auxiliary_database_holds_what_was_dumped() {
    let folder = tempfile::tempdir().unwrap();
    let dump = projinfo(
        &[
            "--dump-db-structure",
            "--output-id",
            "HOBU:XXXX",
            "EPSG:4326",
        ],
        &[],
        folder.path(),
    );
    assert_eq!(dump.code, Some(0), "{}", dump.errors);
    let database = folder.path().join("aux.db");
    rusqlite::Connection::open(&database)
        .unwrap()
        // The `sqlite3` of the shell script does not check foreign keys.
        .execute_batch(&format!("PRAGMA foreign_keys = OFF;\n{}", dump.output))
        .unwrap();

    let database = database.to_str().unwrap();
    let run = projinfo(&["HOBU:XXXX"], &[("PROJ_AUX_DB", database)], folder.path());
    assert_eq!(run.code, Some(0), "{}", run.errors);
    let expected =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/test/cli/test_projinfo_out.dist");
    let expected = fs::read_to_string(expected).unwrap().replace("\r\n", "\n");
    // The first two lines are the heading of the shell script.
    let expected: Vec<&str> = expected.lines().skip(2).collect();
    let mut actual: Vec<&str> = run.output.lines().collect();
    actual.push("");
    assert_eq!(actual, expected);

    let run = projinfo(
        &["--aux-db-path", database, "HOBU:XXXX", "-o", "PROJ", "-q"],
        &[],
        folder.path(),
    );
    assert_eq!(
        run.output,
        "+proj=longlat +datum=WGS84 +no_defs +type=crs\n"
    );
}

#[test]
fn an_old_variable_gets_a_warning() {
    let folder = tempfile::tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_projinfo"))
        .arg("--help")
        .current_dir(folder.path())
        .env_clear()
        .env("PROJ_LIB", folder.path())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&result.stderr).trim_end(),
        "DeprecationWarning: PROJ_LIB environment variable is deprecated, and will be removed in \
         a future release. You are encouraged to set PROJ_DATA instead."
    );
}

#[test]
fn a_text_can_come_from_a_file() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("crs.txt"), "EPSG:4326\r\n").unwrap();
    let run = projinfo(&["@crs.txt", "-o", "PROJ", "-q"], &[], folder.path());
    assert_eq!(
        run.output,
        "+proj=longlat +datum=WGS84 +no_defs +type=crs\n"
    );
    fs::write(folder.path().join("big.txt"), vec![b' '; 1_000_001]).unwrap();
    let run = projinfo(&["@big.txt"], &[], folder.path());
    assert_eq!(run.errors, "input string: too big file\n");
    assert_eq!(run.code, Some(1));
}

/// One command line with what upstream's program does for it. Only the lines
/// before the usage are kept of an error.
struct Case {
    arguments: &'static [&'static str],
    code: i32,
    output: &'static str,
    errors: &'static str,
}

#[rustfmt::skip]
const CASES: &[Case] = &[
    Case {
        arguments: &["-?"],
        code: 0,
        output: r#"usage: projinfo [-o formats] [-k crs|operation|datum|ensemble|ellipsoid] [--summary] [-q]
                ([--area name_or_code] | [--bbox west_long,south_lat,east_long,north_lat]) 
                [--spatial-test contains|intersects]
                [--crs-extent-use none|both|intersection|smallest]
                [--grid-check none|discard_missing|sort|known_available] 
                [--pivot-crs always|if_no_direct_transformation|never|{auth:code[,auth:code]*}]
                [--show-superseded] [--hide-ballpark] [--accuracy {accuracy}]
                [--allow-ellipsoidal-height-as-vertical-crs]
                [--boundcrs-to-wgs84]
                [--authority name]
                [--main-db-path path] [--aux-db-path path]*
                [--identify] [--3d]
                [--output-id AUTH:CODE]
                [--c-ify] [--single-line]
                --searchpaths | --remote-data |
                --list-crs [list-crs-filter] |
                --dump-db-structure [{object_definition} | {object_reference}] |
                {object_definition} | {object_reference} |
                (-s {srs_def} [--s_epoch {epoch}] -t {srs_def} [--t_epoch {epoch}]) |
                ({srs_def} {srs_def})

-o: formats is a comma separated combination of: all,default,PROJ,WKT_ALL,WKT2:2015,WKT2:2019,WKT1:GDAL,WKT1:ESRI,PROJJSON,SQL
    Except 'all' and 'default', other format can be preceded by '-' to disable them

list-crs-filter is a comma separated combination of: allow_deprecated,geodetic,geocentric,
geographic,geographic_2d,geographic_3d,vertical,projected,compound

{object_definition} might be a PROJ string, a WKT string, a AUTHORITY:CODE, or urn:ogc:def:OBJECT_TYPE:AUTHORITY::CODE
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["--quiet", "EPSG:32631", "-o", "PROJ"],
        code: 0,
        output: r#"+proj=utm +zone=31 +datum=WGS84 +units=m +no_defs +type=crs
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["--guess-dialect", r#"GEOGCS["GCS_a",DATUM["b",SPHEROID["c",6378137,298]],PRIMEM["g",0],UNIT["degree",0.0174532925199433]]"#, "-o", "PROJ"],
        code: 0,
        output: r#"Guessed WKT dialect: WKT1_ESRI
PROJ.4 string:
+proj=longlat +a=6378137 +rf=298 +no_defs +type=crs
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["--guess-dialect", "EPSG:4326", "-o", "PROJ", "-q"],
        code: 0,
        output: r#"Guessed WKT dialect: Not WKT / unknown
+proj=longlat +datum=WGS84 +no_defs +type=crs
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["--lax", "EPSG:4979", "-o", "WKT1:ESRI", "-q"],
        code: 0,
        output: r#"GEOGCS["WGS_1984_3D",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433],LINUNIT["Meter",1.0]]

"#,
        errors: r#""#,
    },
    Case {
        arguments: &["--no-proj-grid-alternatives", "-s", "EPSG:4267", "-t", "EPSG:4269", "--bbox", "-100,30,-90,40", "-o", "PROJ", "-q"],
        code: 0,
        output: r#"+proj=noop
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["--no-proj-grid-alternatives", "-k", "operation", "EPSG:1313", "-o", "PROJ"],
        code: 0,
        output: r#"PROJ string:
+proj=pipeline
  +step +proj=axisswap +order=2,1
  +step +proj=unitconvert +xy_in=deg +xy_out=rad
  +step +proj=hgridshift +grids=ca_nrc_ntv2_0.tif
  +step +proj=unitconvert +xy_in=rad +xy_out=deg
  +step +proj=axisswap +order=2,1
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["EPSG:4326", "-o", "PROJJSON", "-q", "--c-ify", "--single-line"],
        code: 0,
        output: r#""{\"$schema\":\"https://proj.org/schemas/v0.7/projjson.schema.json\",\"type\":\"GeographicCRS\",\"name\":\"WGS 84\",\"datum_ensemble\":{\"name\":\"World Geodetic System 1984 ensemble\",\"members\":[{\"name\":\"World Geodetic System 1984 (Transit)\",\"id\":{\"authority\":\"EPSG\",\"code\":1166}},{\"name\":\"World Geodetic System 1984 (G730)\",\"id\":{\"authority\":\"EPSG\",\"code\":1152}},{\"name\":\"World Geodetic System 1984 (G873)\",\"id\":{\"authority\":\"EPSG\",\"code\":1153}},{\"name\":\"World Geodetic System 1984 (G1150)\",\"id\":{\"authority\":\"EPSG\",\"code\":1154}},{\"name\":\"World Geodetic System 1984 (G1674)\",\"id\":{\"authority\":\"EPSG\",\"code\":1155}},{\"name\":\"World Geodetic System 1984 (G1762)\",\"id\":{\"authority\":\"EPSG\",\"code\":1156}},{\"name\":\"World Geodetic System 1984 (G2139)\",\"id\":{\"authority\":\"EPSG\",\"code\":1309}},{\"name\":\"World Geodetic System 1984 (G2296)\",\"id\":{\"authority\":\"EPSG\",\"code\":1383}}],\"ellipsoid\":{\"name\":\"WGS 84\",\"semi_major_axis\":6378137,\"inverse_flattening\":298.257223563},\"accuracy\":\"2.0\",\"id\":{\"authority\":\"EPSG\",\"code\":6326}},\"coordinate_system\":{\"subtype\":\"ellipsoidal\",\"axis\":[{\"name\":\"Geodetic latitude\",\"abbreviation\":\"Lat\",\"direction\":\"north\",\"unit\":\"degree\"},{\"name\":\"Geodetic longitude\",\"abbreviation\":\"Lon\",\"direction\":\"east\",\"unit\":\"degree\"}]},\"scope\":\"Horizontal component of 3D system.\",\"area\":\"World.\",\"bbox\":{\"south_latitude\":-90,\"west_longitude\":-180,\"north_latitude\":90,\"east_longitude\":180},\"id\":{\"authority\":\"EPSG\",\"code\":4326}}"
"#,
        errors: r#""#,
    },
    Case {
        arguments: &[r#""GEOGCRS[\"a\",DATUM[\"b\",ELLIPSOID[\"c\",6378137,298]],CS[ellipsoidal,2],AXIS[\"d\",north],AXIS[\"e\",east],ANGLEUNIT[\"degree\",0.0174532925199433]]""#, "-o", "PROJ"],
        code: 0,
        output: r#"PROJ.4 string:
+proj=longlat +a=6378137 +rf=298 +no_defs +type=crs
"#,
        errors: r#""#,
    },
    Case {
        arguments: &[r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],UNIT["degree",0.0174532925199433]]"#, "-o", "PROJ"],
        code: 0,
        output: r#"PROJ.4 string:
+proj=longlat +datum=WGS84 +no_defs +type=crs
"#,
        errors: r#"Warning: GEOGCS should have a PRIMEM node
Grammar error: Parsing error : syntax error, unexpected UNIT, expecting PRIMEM. Error occurred around:
HEROID["WGS 84",6378137,298.257223563]],UNIT["degree",0.0174532925199433]]
                                        ^
"#,
    },
    Case {
        arguments: &[r#"GEOGCS["a",DATUM["b",SPHEROID["c",6378137,298]],PRIMEM["g",0],UNIT["degree",0.0174532925199433]]]"#, "-o", "PROJ"],
        code: 0,
        output: r#"PROJ.4 string:
+proj=longlat +a=6378137 +rf=298 +no_defs +type=crs
"#,
        errors: r#"Grammar error: Parsing error : syntax error, unexpected ']', expecting end of string. Error occurred around:
g",0],UNIT["degree",0.0174532925199433]]]
                                        ^
"#,
    },
    Case {
        arguments: &[r#"GEOGCRS["a",DATUM["b",ELLIPSOID["c",6378137,298]],CS[ellipsoidal,2],AXIS["a",north],AXIS["b",east],ANGLEUNIT["degree",0.0174532925199433],FOO[1]]"#, "-o", "PROJ"],
        code: 0,
        output: r#"PROJ.4 string:
+proj=longlat +a=6378137 +rf=298 +no_defs +type=crs
"#,
        errors: r#"Grammar error: Parsing error : syntax error, unexpected $undefined. Error occurred around:
,ANGLEUNIT["degree",0.0174532925199433],FOO[1]]
                                        ^
"#,
    },
    Case {
        arguments: &[r#"GEOGCS["a",SPHEROID["c",6378137,1]]"#],
        code: 1,
        output: r#""#,
        errors: r#"input string: parsing of 'GEOGCS["a",SPHEROID["c",6378137,1]]' failed: Missing DATUM or ENSEMBLE node
"#,
    },
    Case {
        arguments: &["-s", "EPSG:2393", "-t", "EPSG:3067", "--spatial-test", "intersects", "-o", "WKT1:GDAL,SQL", "--output-id", "A:B", "-q"],
        code: 1,
        output: r#""#,
        errors: r#"-q can only be used with a single output format
"#,
    },
    Case {
        arguments: &["-s", "EPSG:2393", "-t", "EPSG:3067", "-o", "WKT2:2015", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to WKT2:2015: Transformation can only be exported to WKT2:2019
"#,
    },
    Case {
        arguments: &["EPSG:8857", "-o", "WKT1:GDAL", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to WKT1:GDAL: Unsupported conversion method: Equal Earth
"#,
    },
    Case {
        arguments: &["EPSG:4978", "-o", "WKT1:ESRI", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to WKT1:ESRI: Geocentric CRS not supported in WKT1_ESRI
"#,
    },
    Case {
        arguments: &["EPSG:4979", "-o", "WKT1:GDAL", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to WKT1:GDAL: WKT1 does not support Geographic 3D CRS.
"#,
    },
    Case {
        arguments: &["EPSG:4326@2025.5", "-o", "WKT2:2015", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to WKT2:2015: CoordinateMetadata can only be exported since WKT2:2019
"#,
    },
    Case {
        arguments: &["-s", "EPSG:4326", "-t", "EPSG:32631", "--bbox", "0,-200,10,200", "--summary"],
        code: 0,
        output: r#"Candidate operations found: 0
Note: using '--spatial-test intersects' would bring more results (1)
"#,
        errors: r#"Warning: suspicious south latitude: -200
Warning: suspicious north latitude: 200
"#,
    },
    Case {
        arguments: &["-s", "EPSG:4326", "-t", "EPSG:32631", "--area", "EPSG:999999"],
        code: 1,
        output: r#""#,
        errors: r#"Area of use retrieval failed: extent not found
"#,
    },
    Case {
        arguments: &["-s", "EPSG:4326", "-t", "EPSG:32631", "--area", "nowhere_at_all"],
        code: 1,
        output: r#""#,
        errors: r#"No area of use matching provided name
"#,
    },
    Case {
        arguments: &["-s", "EPSG:4326", "--s_epoch", "abc", "-t", "EPSG:32631"],
        code: 1,
        output: r#""#,
        errors: r#"outputOperations() failed with: stod
"#,
    },
    Case {
        arguments: &["-s", "EPSG:6326", "-t", "EPSG:4326"],
        code: 0,
        output: r#""#,
        errors: r#"source CRS: parsing of 'EPSG:6326' failed: crs not found
"#,
    },
    Case {
        arguments: &["-s", "EPSG:4326", "-t", "EPSG:999999"],
        code: 0,
        output: r#""#,
        errors: r#"target CRS: parsing of 'EPSG:999999' failed: crs not found
"#,
    },
    Case {
        arguments: &["-k", "operation", "NAD27 to NAD83 (1)", "-o", "PROJ", "-q"],
        code: 0,
        output: r#"+proj=pipeline
  +step +proj=axisswap +order=2,1
  +step +proj=unitconvert +xy_in=deg +xy_out=rad
  +step +proj=hgridshift +grids=us_noaa_conus.tif
  +step +proj=unitconvert +xy_in=rad +xy_out=deg
  +step +proj=axisswap +order=2,1
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["-k", "datum", "World Geodetic System"],
        code: 1,
        output: r#""#,
        errors: r#"input string: several objects matching this name: World Geodetic System 1972, World Geodetic System 1966, World Geodetic System 1984 (G730), World Geodetic System 1984 (G873), World_Geodetic_System_1984_(G730), World_Geodetic_System_1984_(G873), ...
"#,
    },
    Case {
        arguments: &["--identify", "+proj=longlat +ellps=intl +towgs84=-87,-98,-121 +type=crs", "-o", "PROJ", "-q"],
        code: 0,
        output: r#"+proj=longlat +ellps=intl +towgs84=-87,-98,-121,0,0,0,0 +no_defs +type=crs

Identification match count: 1
BoundCRS of EPSG:4230: 60 %
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["@missing-file"],
        code: 1,
        output: r#""#,
        errors: r#"input string: cannot open missing-file
"#,
    },
    Case {
        arguments: &["--authority", "EPSG", "--list-crs", "vertical", "--bbox", "2,49,3,50"],
        code: 0,
        output: r#""#,
        errors: r#""#,
    },
    Case {
        arguments: &["--pivot-crs", "a:b:c"],
        code: 1,
        output: r#""#,
        errors: r#"Unrecognized value for option --grid-check: a:b:c
"#,
    },
    Case {
        arguments: &["--HELP"],
        code: 1,
        output: r#""#,
        errors: r#"Unrecognized option: --HELP
"#,
    },
    Case {
        arguments: &["-s", "EPSG:2393", "-t", "EPSG:3067", "--spatial-test", "intersects", "-o", "SQL", "--output-id", "A:B", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to SQL: getInsertStatementsFor(): unhandled type of object
"#,
    },
    Case {
        arguments: &["-s", "EPSG:2393", "-t", "EPSG:3067", "-o", "SQL", "--output-id", "A:B", "--area", "EPSG:1095"],
        code: 0,
        output: r#"Candidate operations found: 1
Note: using '--spatial-test intersects' would bring more results (3)
-------------------------------------
Operation No. 1:

unknown id, Inverse of Finland Uniform Coordinate System + Ballpark geographic offset from KKJ to ETRS89-FIN [EUREF-FIN] + TM35FIN, unknown accuracy, World, has ballpark transformation

SQL:
"#,
        errors: r#"Error when exporting to SQL: getInsertStatementsFor(): unhandled type of object
"#,
    },
    Case {
        arguments: &["-k", "operation", "Amersfoort to ETRS89 (9)", "-o", "PROJ", "-q"],
        code: 0,
        output: r#"+proj=pipeline
  +step +proj=axisswap +order=2,1
  +step +proj=unitconvert +xy_in=deg +xy_out=rad
  +step +proj=hgridshift +grids=nl_nsgi_rdtrans2018.tif
  +step +proj=unitconvert +xy_in=rad +xy_out=deg
  +step +proj=axisswap +order=2,1
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["+proj=ob_tran +o_proj=longlat +o_lat_p=30 +lon_0=10 +datum=WGS84 +type=crs", "-o", "WKT1:GDAL", "-q"],
        code: 0,
        output: r#""#,
        errors: r#"Error when exporting to WKT1:GDAL: DerivedGeographicCRS can only be exported to WKT2
"#,
    },
    Case {
        arguments: &[r#"GEOGCS["a",DATUM["b",SPHEROID["c",6378137]],PRIMEM["g",0],UNIT["degree",0.0174532925199433]]"#],
        code: 1,
        output: r#""#,
        errors: r#"input string: parsing of 'GEOGCS["a",DATUM["b",SPHEROID["c",6378137]],PRIMEM["g",0],UNIT["degree",0.0174532925199433]]' failed: not enough children in SPHEROID node
"#,
    },
    Case {
        arguments: &["EPSG:2056", "-o", "SQL", "--output-id", "A:B", "-q"],
        code: 0,
        output: r#"INSERT INTO conversion VALUES('A','CONVERSION_B','Swiss Oblique Mercator 1995','','EPSG','9815','Hotine Oblique Mercator (variant B)','EPSG','8811','Latitude of projection centre',46.9524055555556,'EPSG','9122','EPSG','8812','Longitude of projection centre',7.43958333333333,'EPSG','9122','EPSG','8813','Azimuth at projection centre',90,'EPSG','9122','EPSG','8814','Angle from Rectified to Skew Grid',90,'EPSG','9122','EPSG','8815','Scale factor at projection centre',1,'EPSG','9201','EPSG','8816','Easting at projection centre',2600000,'EPSG','9001','EPSG','8817','Northing at projection centre',1200000,'EPSG','9001',0);
INSERT INTO usage VALUES('A','USAGE_CONVERSION_B','conversion','A','CONVERSION_B','EPSG','1226','EPSG','1092');
INSERT INTO projected_crs VALUES('A','B','CH1903+ / LV95','','EPSG','4400','EPSG','4150','A','CONVERSION_B',NULL,0);
INSERT INTO usage VALUES('A','USAGE_PROJECTED_CRS_B','projected_crs','A','B','EPSG','1226','EPSG','1092');
"#,
        errors: r#""#,
    },
    Case {
        arguments: &["EPSG:8857", "-o", "WKT1:ESRI", "-q"],
        code: 0,
        output: r#"PROJCS["WGS_1984_Equal_Earth_Greenwich",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Equal_Earth"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",0.0],UNIT["Meter",1.0]]

"#,
        errors: r#""#,
    },
];

#[test]
fn options_do_what_upstream_does() {
    let folder = tempfile::tempdir().unwrap();
    let mut differences = Vec::new();
    for case in CASES {
        let run = projinfo(case.arguments, &[], folder.path());
        let mut errors = run.errors;
        if let Some(usage) = errors.find("\nusage:") {
            errors.truncate(usage + 1);
        }
        if (run.code, run.output.as_str(), errors.as_str())
            != (Some(case.code), case.output, case.errors)
        {
            differences.push(format!(
                "##### {:?}: code {:?}\n{}--- errors\n{errors}",
                case.arguments, run.code, run.output
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
