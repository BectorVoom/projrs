//! Runs of `gie`, compared with the model in `docs/design/quint/gie_run.qnt`.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;

use projrs_cli::{Streams, gie};
use serde::Deserialize;

const RUNS: &str = include_str!("../../../tests/data/models/gie_run.json");

#[derive(Deserialize)]
struct Model {
    rules: BTreeSet<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    commands: Vec<String>,
    succeeded: usize,
    failed: usize,
    skipped: usize,
    skips_all: bool,
    rules: BTreeSet<String>,
}

#[test]
fn runs_match_the_model() {
    let model: Model = serde_json::from_str(RUNS).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("case.gie");
    let mut covered = BTreeSet::new();
    for case in &model.cases {
        let text = format!("<gie>\n{}\n</gie>\n", case.commands.join("\n"));
        fs::write(&path, &text).unwrap();
        let [mut output, mut errors] = [Vec::new(), Vec::new()];
        let mut streams = Streams {
            input: &mut std::io::empty(),
            output: &mut output,
            errors: &mut errors,
        };
        // The second file shows whether `skip` lasts.
        let file = path.to_str().unwrap().to_owned();
        let arguments = ["-v".to_owned(), file.clone(), file];
        let code = gie::main("gie", &arguments, &mut streams).unwrap();
        let output = String::from_utf8(output).unwrap();
        let (succeeded, failed, skipped) = (case.succeeded, case.failed, case.skipped);
        let word = if failed > 0 { "FAILED!" } else { "failed." };
        let total = format!(
            "total: {succeeded:2} tests succeeded, {skipped:2} tests skipped, {failed:2} tests {word}\n"
        );
        assert!(output.contains(&total), "{text}\n{total}\n{output}");
        let files = output.matches("\ntotal: ").count();
        assert_eq!(
            files,
            if case.skips_all { 1 } else { 2 },
            "{text}\n{output}"
        );
        assert_eq!(code == 0, output.matches("FAILED!").count() == 0, "{text}");
        covered.extend(case.rules.iter().cloned());
    }
    assert_eq!(covered, model.rules);
}
