// Upstream: PROJ/test/cli/test_cs2cs_locale.sh

//! Upstream's script of the same name. Its expected output is read from
//! `test_cs2cs_locale_out.dist`. The script's locale with a decimal comma has no
//! meaning here: the program never reads the locale.

#![allow(clippy::unwrap_used)]

mod data_directory;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use data_directory::data_directory;

const LONG_RULE: &str = "##############################################################";
const SHORT_RULE: &str = "#############################################################";

/// The rule and title of a section, the arguments, and the input.
const SECTIONS: &[(&str, &str, &str, &str)] = &[
    (
        LONG_RULE,
        "Between two 3parameter approximations on same ellipsoid",
        "+proj=latlong +ellps=bessel +towgs84=5,0,0 \
         +to +proj=latlong +ellps=bessel +towgs84=1,0,0 -E",
        "0d00'00.000\"W 0d00'00.000\"N 0.0\n79d00'00.000\"W 45d00'00.000\"N 0.0\n",
    ),
    (
        LONG_RULE,
        "Test input in grad",
        "EPSG:4807 EPSG:27572 -E",
        "64.44444444 2.9586342556\n",
    ),
    (
        LONG_RULE,
        "Test geocentric x/y/z generation.",
        "+proj=latlong +datum=WGS84 +to +proj=geocent +datum=WGS84 -E",
        "0d00'00.001\"W 0d00'00.001\"N 0.0\n0d00'00.001\"W 0d00'00.001\"N 10.0\n\
         79d00'00.000\"W 45d00'00.000\"N 0.0\n45d00'00.000\"W 89d59'59.990\"N 0.0\n",
    ),
    (
        LONG_RULE,
        "Test geocentric x/y/z consumption.",
        "+proj=geocent +datum=WGS84 +to +proj=latlong +datum=WGS84 -E",
        "6378137.00      -0.00 0.00\n6378147.00      -0.00 0.00\n\
         861996.98       -4434590.01 4487348.41\n0.00    -0.00 6356752.31\n",
    ),
    (
        SHORT_RULE,
        "Test conversion from geodetic latlong to geocentric latlong",
        "+proj=latlong +datum=WGS84 +to +proj=latlong +datum=WGS84 +geoc -E",
        "0d00'00.000\"W 0d00'00.000\"N 0.0\n79d00'00.000\"W 45d00'00.000\"N 0.0\n\
         12d00'00.000\"W 45d00'00.000\"N 0.0\n0d00'00.000\"W 90d00'00.000\"N 0.0\n",
    ),
    (
        SHORT_RULE,
        "Test conversion from geocentric latlong to geodetic latlong",
        "+proj=latlong +datum=WGS84 +geoc +to +proj=latlong +datum=WGS84 -E",
        "0d00'00.000\"W 0d00'00.000\"N 0.0\n79d00'00.000\"W 44d48'27.276\"N 0.000\n\
         12d00'00.000\"W 44d48'27.276\"N 0.0\n0d00'00.000\"W 90d00'00.000\"N 0.0\n",
    ),
];

/// As `diff -b` compares: the amount of white space does not matter.
fn words_of_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

#[test]
fn cs2cs_locale() {
    let data = data_directory("cs2cs_locale");
    let mut output = String::new();
    for (rule, title, arguments, input) in SECTIONS {
        output.push_str(&format!("{rule}\n{title}\n"));
        let mut child = Command::new(env!("CARGO_BIN_EXE_cs2cs"))
            .args(arguments.split_whitespace())
            .env("PROJ_DATA", data)
            .env("PROJ_USE_ENV_LOCALE", "1")
            .env("LC_ALL", "fr_FR.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(result.status.success(), "{arguments}");
        output.push_str(&String::from_utf8(result.stdout).unwrap());
    }
    let expected = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../PROJ/test/cli/test_cs2cs_locale_out.dist");
    let expected = fs::read_to_string(expected).unwrap();
    assert_eq!(words_of_lines(&output), words_of_lines(&expected));
}
