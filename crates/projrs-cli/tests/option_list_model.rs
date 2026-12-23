//! Every list of up to four arguments, compared with the table that Lean writes. See
//! `docs/design/lean/Projrs/OptionList.lean`.

#![allow(clippy::unwrap_used)]

use projrs_cli::options::{Options, Syntax};

const TABLE: &str = include_str!("../../../tests/data/models/option_list.txt");
const SYNTAX: Syntax = Syntax {
    flags: "v",
    keys: "o",
    long_flags: &["v=verbose"],
    long_keys: &["o=output"],
};

/// The argument for a letter of the table. `is_long` chooses names in place of letters.
fn argument(kind: char, position: usize, is_long: bool) -> String {
    match (kind, is_long) {
        ('v', false) => "-v".to_owned(),
        ('v', true) => "--verbose".to_owned(),
        ('o', false) => "-o".to_owned(),
        ('o', true) => "--output".to_owned(),
        ('f', false) => format!("-of{position}"),
        ('f', true) => format!("--output=f{position}"),
        ('x', false) => "-x".to_owned(),
        ('x', true) => "--unknown".to_owned(),
        ('p', _) => format!("+p{position}"),
        ('w', _) => format!("w{position}"),
        ('b', _) => "--".to_owned(),
        _ => unreachable!("unknown kind {kind}"),
    }
}

fn check(kinds: &str, result: &str, is_long: bool) {
    let arguments = kinds.char_indices();
    let arguments: Vec<_> = arguments
        .map(|(position, kind)| argument(kind, position, is_long))
        .collect();
    let parsed = Options::parse(&SYNTAX, &arguments);
    let fault = match result {
        "invalid" => Some("Invalid option"),
        "no-value" => Some("issing arg"),
        "minus-after-plus" => Some("Minus options must come first"),
        _ => None,
    };
    if let Some(fault) = fault {
        let text = parsed.unwrap_err();
        assert!(
            text.replace("Missing", "missing").contains(fault),
            "{arguments:?}: {text}"
        );
        return;
    }
    let options = parsed.unwrap();
    let sizes: Vec<usize> = result
        .split(',')
        .map(|size| size.parse().unwrap())
        .collect();
    let [of_options, of_operation, of_border, _] = sizes[..] else {
        unreachable!("four sizes in {result}");
    };
    let (given, rest) = arguments.split_at(of_options);
    let (operation, rest) = rest.split_at(of_operation);
    assert_eq!(options.operation, operation, "{arguments:?}");
    assert_eq!(options.files, rest[of_border..], "{arguments:?}");
    let is_flag = |argument: &&String| ["-v", "--verbose"].contains(&argument.as_str());
    assert_eq!(
        options.count("v"),
        given.iter().filter(is_flag).count(),
        "{arguments:?}"
    );
    let value = given.iter().rev().find_map(|argument| {
        let value = argument
            .strip_prefix("-o")
            .or(argument.strip_prefix("--output="));
        value
            .filter(|value| !value.is_empty())
            .or(argument.starts_with('w').then_some(argument))
    });
    assert_eq!(options.value("o"), value, "{arguments:?}");
}

#[test]
fn all_lists_match_the_model() {
    let mut count = 0;
    let mut results = std::collections::BTreeSet::new();
    for line in TABLE.lines().filter(|line| !line.starts_with('#')) {
        let (kinds, result) = line.split_once(' ').unwrap();
        check(kinds, result, false);
        check(kinds, result, true);
        results.insert(result);
        count += 1;
    }
    assert_eq!(count, 7 + 7 * 7 + 7 * 7 * 7 + 7 * 7 * 7 * 7);
    for result in ["invalid", "no-value", "minus-after-plus", "1,1,1,1"] {
        assert!(results.contains(result), "no case with {result}");
    }
}
