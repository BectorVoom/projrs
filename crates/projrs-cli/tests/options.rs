//! The options of `cct` and `gie`. The expected results are those of upstream's
//! `optargpm.h`.

#![allow(clippy::unwrap_used)]

use projrs_cli::options::{Options, Syntax};

const SYNTAX: Syntax = Syntax {
    flags: "hvI",
    keys: "od",
    long_flags: &["v=verbose", "version"],
    long_keys: &["o=output", "skip"],
};

fn parse(line: &str) -> Result<Options, String> {
    let arguments: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    Options::parse(&SYNTAX, &arguments)
}

#[test]
fn letters_and_names_are_the_same_option() {
    let options = parse("-vvI --verbose --output=a -d10 -o b +proj=utm +zone=32 in out").unwrap();
    assert_eq!(options.count("v"), 3);
    assert_eq!(options.count("verbose"), 3);
    assert_eq!(options.count("I"), 1);
    assert_eq!(options.count("version"), 0);
    assert_eq!(options.value("o"), Some("b"));
    assert_eq!(options.value("output"), Some("b"));
    assert_eq!(options.value("d"), Some("10"));
    assert_eq!(options.value("skip"), None);
    assert_eq!(options.operation, ["+proj=utm", "+zone=32"]);
    assert_eq!(options.files, ["in", "out"]);
}

#[test]
fn a_border_allows_words_without_a_plus() {
    let options = parse("-I proj=utm zone=32 -- in").unwrap();
    assert_eq!(options.operation, ["proj=utm", "zone=32"]);
    assert_eq!(options.files, ["in"]);
}

#[test]
fn wrong_options_have_a_text() {
    for (line, text) in [
        ("--invalid", "Invalid option \"invalid\""),
        ("--invalid=3", "Invalid option \"invalid\""),
        ("-x", "Invalid option \"x\""),
        ("--", "Invalid option \"\""),
        ("--verbose=3", "Option \"verbose=3\" takes no arguments"),
        ("--output", "Missing argument for option \"output\""),
        ("--output -v", "Missing argument for option \"output\""),
        ("-o +proj=utm", "Bad or missing arg for option \"o\""),
        (
            "+proj=utm -v",
            "Minus options must come first, then the plus options",
        ),
    ] {
        assert_eq!(parse(line).unwrap_err(), text, "{line}");
    }
}

#[test]
fn a_flag_counts_at_most_twenty_times() {
    assert_eq!(
        parse(&format!("-{}", "v".repeat(30))).unwrap().count("v"),
        20
    );
}
