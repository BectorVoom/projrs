// Upstream: PROJ/test/cli/run_cli_test.py

//! Runs upstream's tests of the command-line programs, `PROJ/test/cli/*.yaml`.
//!
//! `PROJRS_TEST_NETWORK=1` also runs the ones that need the server of PROJ.
//! `PROJRS_TEST_CASE=<text>` runs only cases whose arguments or comment have this
//! text.

#![allow(clippy::unwrap_used, clippy::panic)]

mod data_directory;

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use data_directory::data_directory;
use regex::Regex;
use serde::Deserialize;
use serde_yaml_ng::{Mapping, Value};

#[derive(Deserialize)]
struct Suite {
    exe: String,
    #[serde(default)]
    env: Mapping,
    tests: Vec<Mapping>,
}

type Environment = BTreeMap<String, String>;

/// The text of a scalar. YAML 1.2 reads `YES` and `ON` as texts.
fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => value.clone(),
        other => panic!("no text: {other:?}"),
    }
}

fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::Sequence(values) => values.iter().map(text).collect(),
        value => vec![text(value)],
    }
}

/// Splits a command line like a POSIX shell.
fn split_arguments(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (Some(open), _) if letter == open => quote = None,
            (Some('"'), '\\') => {
                let next = letters.next().unwrap();
                let word = word.get_or_insert_default();
                if !matches!(next, '"' | '\\') {
                    word.push('\\');
                }
                word.push(next);
            }
            (Some(_), _) => word.get_or_insert_default().push(letter),
            (None, '\'' | '"') => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (None, '\\') => word.get_or_insert_default().extend(letters.next()),
            (None, _) if letter.is_whitespace() => words.extend(word.take()),
            (None, _) => word.get_or_insert_default().push(letter),
        }
    }
    assert!(quote.is_none(), "open quote in `{line}`");
    words.extend(word);
    words
}

/// Replaces `$NAME` and `${NAME}`.
fn substitute(value: &str, environment: &Environment) -> String {
    let variable = Regex::new(r"\$(?:(\w+)|\{(\w+)\})").unwrap();
    variable
        .replace_all(value, |found: &regex::Captures<'_>| {
            let name = found.get(1).or(found.get(2)).unwrap().as_str();
            environment[name].clone()
        })
        .into_owned()
}

fn lines(value: &str) -> Vec<String> {
    let mut value = value.to_owned();
    if !value.is_empty() && !value.ends_with('\n') {
        value.push('\n');
    }
    value.split_inclusive('\n').map(str::to_owned).collect()
}

/// Applies `grep`, `sort`, and similar keys, in the order of the file.
fn filter(case: &Mapping, mut output: Vec<String>) -> Vec<String> {
    for (key, value) in case {
        match text(key).as_str() {
            "grep" => {
                for pattern in texts(value) {
                    let pattern = Regex::new(&pattern).unwrap();
                    output.retain(|line| pattern.is_match(line));
                }
            }
            "grep-v" => {
                for pattern in texts(value) {
                    let pattern = Regex::new(&pattern).unwrap();
                    output.retain(|line| !pattern.is_match(line));
                }
            }
            "sub" => {
                let [pattern, replacement] = texts(value).try_into().unwrap();
                let pattern = Regex::new(&pattern).unwrap();
                for line in &mut output {
                    *line = pattern.replace_all(line, &replacement).into_owned();
                }
            }
            "head" => output.truncate(text(value).parse().unwrap()),
            "tail" => {
                let count: usize = text(value).parse().unwrap();
                output.drain(..output.len().saturating_sub(count));
            }
            "sort" => output.sort(),
            _ => {}
        }
    }
    output
}

const KEYS: &[&str] = &[
    "args", "comment", "env", "in", "input", "stdout", "stderr", "out", "exitcode", "skipif",
    "file", "tmpdir", "grep", "grep-v", "sub", "head", "tail", "sort",
];

/// Runs one case, and returns what differs.
fn run_case(executable: &str, suite: &Suite, case: &Mapping) -> Vec<String> {
    for key in case.keys() {
        assert!(KEYS.contains(&text(key).as_str()), "unknown key {key:?}");
    }
    let folder = tempfile::tempdir().unwrap();
    let work = folder.path().join("work");
    fs::create_dir(&work).unwrap();
    let user = folder.path().join("user");
    fs::create_dir(&user).unwrap();
    let mut environment = Environment::from([
        ("PWD".into(), work.display().to_string()),
        (
            "PROJ_DATA".into(),
            data_directory("upstream_cases").display().to_string(),
        ),
        (
            "PROJ_USER_WRITABLE_DIRECTORY".into(),
            user.display().to_string(),
        ),
    ]);
    // Upstream joins paths with `:` in its files.
    let separator = if cfg!(windows) { ";" } else { ":" };
    let set = |environment: &mut Environment, values: &Mapping| {
        let new: Environment = values
            .iter()
            .map(|(name, value)| {
                let value = text(value).replace(':', separator);
                (text(name), substitute(&value, environment))
            })
            .collect();
        environment.extend(new);
    };
    set(&mut environment, &suite.env);

    let mut arguments = match case.get("args") {
        None => Vec::new(),
        Some(Value::String(line)) => split_arguments(line),
        Some(list) => texts(list),
    };
    if let Some(options) = case.get("tmpdir") {
        let folder = folder.path().join("copies");
        fs::create_dir(&folder).unwrap();
        environment.insert("tmpdir".into(), folder.display().to_string());
        for file in options.get("copy").map(texts).unwrap_or_default() {
            let file = substitute(&file, &environment);
            let name = Path::new(&file).file_name().unwrap();
            fs::copy(&file, folder.join(name)).unwrap();
        }
        for argument in &mut arguments {
            *argument = argument.replace("$tmpdir", &environment["tmpdir"]);
        }
    }
    if let Some(Value::Mapping(values)) = case.get("env") {
        set(&mut environment, values);
    }
    let files = match case.get("file") {
        None => Vec::new(),
        Some(Value::Sequence(files)) => files.clone(),
        Some(file) => vec![file.clone()],
    };
    for file in files {
        let name = substitute(&text(&file["name"]), &environment);
        fs::write(work.join(name), lines(&text(&file["content"])).concat()).unwrap();
    }

    let mut command = Command::new(executable);
    command.args(&arguments).current_dir(&work).env_clear();
    // Windows needs a few of its own variables to start a program.
    command.envs(std::env::vars().filter(|(name, _)| cfg!(windows) && !name.starts_with("PROJ")));
    command.envs(&environment).stdin(Stdio::piped());
    let has_joined_output = case.contains_key("out");
    let (mut reader, writer) = std::io::pipe().unwrap();
    let (mut error_reader, error_writer) = std::io::pipe().unwrap();
    if has_joined_output {
        command.stderr(writer.try_clone().unwrap());
        drop(error_writer);
    } else {
        command.stderr(error_writer);
    }
    command.stdout(writer);
    let mut child = command.spawn().unwrap();
    // The command holds the other ends of the pipes.
    drop(command);
    let input = case.get("in").or(case.get("input"));
    let input = input.map(|value| lines(&text(value)).concat());
    let mut stdin = child.stdin.take().unwrap();
    let (output, errors) = std::thread::scope(|scope| {
        // A program may end without reading its input.
        scope.spawn(move || drop(stdin.write_all(input.unwrap_or_default().as_bytes())));
        let errors = scope.spawn(move || {
            let mut bytes = Vec::new();
            error_reader.read_to_end(&mut bytes).unwrap();
            bytes
        });
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        (bytes, errors.join().unwrap())
    });
    let code = child.wait().unwrap().code();

    let read = |bytes: &[u8]| {
        let all = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        filter(case, all.split_inclusive('\n').map(str::to_owned).collect())
    };
    let mut differences = Vec::new();
    let mut compare = |name: &str, expected: Option<&Value>, actual: Vec<String>| {
        if let Some(expected) = expected {
            let expected = lines(&text(expected));
            if expected != actual {
                differences.push(format!(
                    "--- expected {name}\n{}+++ actual {name}\n{}",
                    expected.concat(),
                    actual.concat()
                ));
            }
        }
    };
    compare("out", case.get("out"), read(&output));
    compare("stdout", case.get("stdout"), read(&output));
    compare("stderr", case.get("stderr"), read(&errors));
    let expected = case
        .get("exitcode")
        .map_or(0, |code| code.as_i64().unwrap());
    if code.map(i64::from) != Some(expected) {
        differences.push(format!(
            "exit code {code:?} instead of {expected}\n{}",
            String::from_utf8_lossy(&errors)
        ));
    }
    differences
}

fn run_suite(name: &str, executable: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/test/cli");
    let source = fs::read_to_string(path.join(name)).unwrap();
    let suite: Suite = serde_yaml_ng::from_str(&source).unwrap();
    let program = Path::new(executable).file_stem().unwrap();
    assert_eq!(suite.exe, program.to_string_lossy());
    let wanted = std::env::var("PROJRS_TEST_CASE").unwrap_or_default();
    let cases: Vec<_> = suite
        .tests
        .iter()
        .filter(|case| {
            ["args", "comment"].iter().any(|key| {
                let value = case.get(*key).map(texts).unwrap_or_default();
                value.join(" ").contains(&wanted)
            })
        })
        .collect();
    assert!(!cases.is_empty());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failures = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(case) = cases.get(index) else {
                        return;
                    };
                    let differences = run_case(executable, &suite, case);
                    if !differences.is_empty() {
                        let arguments = case.get("args").map(texts).unwrap_or_default();
                        let text = format!(
                            "##### {name} {arguments:?} < {:?}\n{}",
                            case.get("in").map(text),
                            differences.join("\n")
                        );
                        failures.lock().unwrap().insert(index, text);
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    let shown: Vec<_> = failures.values().take(20).cloned().collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases fail\n{}",
        failures.len(),
        cases.len(),
        shown.join("\n")
    );
}

fn has_network() -> bool {
    std::env::var("PROJRS_TEST_NETWORK").is_ok_and(|value| value == "1")
}

macro_rules! suites {
    ($($test:ident: $file:literal, $program:literal;)*) => {
        $(
            #[test]
            fn $test() {
                run_suite($file, env!(concat!("CARGO_BIN_EXE_", $program)));
            }
        )*
        const SUITES: &[&str] = &[$($file),*];
    };
}

suites! {
    cct: "test_cct.yaml", "cct";
    cs2cs_datum_file: "test_cs2cs_datumfile.yaml", "cs2cs";
    cs2cs_flaky: "test_cs2cs_flaky.yaml", "cs2cs";
    cs2cs_ignf: "test_cs2cs_ignf.yaml", "cs2cs";
    cs2cs_ntv2: "test_cs2cs_ntv2.yaml", "cs2cs";
    cs2cs_various: "test_cs2cs_various.yaml", "cs2cs";
    gie: "test_gie.yaml", "gie";
    invproj: "test_invproj.yaml", "invproj";
    proj: "test_proj.yaml", "proj";
    proj_nad27: "test_proj_nad27.yaml", "proj";
    proj_nad83: "test_proj_nad83.yaml", "proj";
    projinfo: "test_projinfo.yaml", "projinfo";
}

const NETWORK_SUITE: &str = "test_cs2cs_grid_network.yaml";

#[test]
fn cs2cs_grid_network() {
    if has_network() {
        run_suite(NETWORK_SUITE, env!("CARGO_BIN_EXE_cs2cs"));
    }
}

#[test]
fn every_suite_runs() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/test/cli");
    let mut files: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".yaml"))
        .collect();
    files.sort();
    let mut known = [SUITES, &[NETWORK_SUITE]].concat();
    known.sort_unstable();
    assert_eq!(files, known);
}
