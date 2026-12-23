//! `cargo xtask gen-models`: test cases from the models in `docs/design`.
//!
//! Quint gives random runs of its models. Of these, only the ones that use a new
//! pair of rules are kept, and some more for models with long runs. Lean writes tables of everything up to a small size.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::{repository_root, run};

const DIRECTORY: &str = "tests/data/models";
/// Names of rules, as the model gives them.
type Rules = BTreeSet<String>;

struct Model {
    name: &'static str,
    max_steps: u32,
    /// This many runs are kept even if they use no new pair of rules.
    min_cases: usize,
    /// Turns the last state of a run into a test case, or skips the run.
    to_case: fn(&Value) -> Result<Option<Value>>,
}

const MODELS: [Model; 6] = [
    Model {
        name: "pipeline",
        max_steps: 25,
        min_cases: 0,
        to_case: pipeline_case,
    },
    Model {
        name: "operation_choice",
        max_steps: 10,
        min_cases: 0,
        to_case: choice_case,
    },
    Model {
        name: "block_cache",
        max_steps: 25,
        min_cases: 60,
        to_case: cache_case,
    },
    Model {
        name: "remote_file",
        max_steps: 50,
        min_cases: 60,
        to_case: remote_case,
    },
    Model {
        name: "batch_run",
        max_steps: 14,
        min_cases: 0,
        to_case: batch_case,
    },
    Model {
        name: "gie_run",
        max_steps: 14,
        min_cases: 0,
        to_case: gie_case,
    },
];

/// Regenerates `tests/data/models`. Needs `quint` and `lake`.
///
/// # Errors
/// Returns an error if a tool fails, or if no run uses a rule of a model.
pub fn generate() -> Result<()> {
    let root = repository_root();
    let output = root.join(DIRECTORY);
    fs::create_dir_all(&output)?;
    run(Command::new("lake")
        .args(["--dir", "docs/design/lean", "exe", "cases"])
        .arg(&output))?;
    // Each model has its own directory, so they can run at the same time.
    std::thread::scope(|scope| {
        let threads = MODELS
            .each_ref()
            .map(|model| scope.spawn(|| generate_model(&root, model)));
        for (model, thread) in MODELS.iter().zip(threads) {
            let Ok(text) = thread.join() else {
                bail!("the thread of {} failed", model.name);
            };
            fs::write(output.join(model.name).with_extension("json"), text?)?;
        }
        Ok(())
    })
}

fn generate_model(root: &Path, model: &Model) -> Result<String> {
    let traces = root.join("target/models").join(model.name);
    if traces.exists() {
        fs::remove_dir_all(&traces)?;
    }
    fs::create_dir_all(&traces)?;
    let source = format!("docs/design/quint/{}.qnt", model.name);
    // One thread and a fixed seed always give the same runs.
    run(Command::new("quint")
        .args(["run", "--verbosity=0", "--seed=1", "--n-threads=1"])
        .args(["--max-samples=4000", "--n-traces=4000", "--invariant=safe"])
        .arg(format!("--max-steps={}", model.max_steps))
        .arg(format!("--out-itf={}/{{seq}}.json", traces.display()))
        .arg(&source))?;

    let all_rules = read_rules(&fs::read_to_string(root.join(&source))?)?;
    let count = fs::read_dir(&traces)?.count();
    let mut cases = Vec::new();
    let mut seen_pairs = BTreeSet::new();
    let mut seen_rules = Rules::new();
    for index in 0..count {
        let text = fs::read_to_string(traces.join(format!("{index}.json")))?;
        let trace = simplify(&serde_json::from_str(&text)?)?;
        let states = trace["states"].as_array().context("no states")?;
        let last = states.last().context("an empty run")?;
        let Some(mut case) = (model.to_case)(last)? else {
            continue;
        };
        let rules = array(&last["rules"])?.iter().map(rule_name);
        let rules = rules.collect::<Result<Rules>>()?;
        let pairs = rules.iter().flat_map(|a| {
            rules
                .range(a.clone()..)
                .map(move |b| (a.clone(), b.clone()))
        });
        let known = seen_pairs.len();
        seen_pairs.extend(pairs);
        if seen_pairs.len() > known || cases.len() < model.min_cases {
            seen_rules.extend(rules.iter().cloned());
            case["rules"] = json!(rules);
            cases.push(case);
        }
    }
    let missing: Vec<_> = all_rules.difference(&seen_rules).collect();
    ensure!(missing.is_empty(), "no run of {source} uses {missing:?}");
    eprintln!("{source}: {} of {count} runs kept", cases.len());

    let lines: Vec<_> = cases.iter().map(Value::to_string).collect();
    Ok(format!(
        "{{\"source\": \"{source}\",\n\"rules\": {},\n\"cases\": [\n{}\n]}}\n",
        json!(all_rules),
        lines.join(",\n")
    ))
}

/// Reads `ALL_RULES` of a model. A rule is a text or a pair of texts.
fn read_rules(source: &str) -> Result<Rules> {
    let start = source.find("val ALL_RULES").context("no ALL_RULES")?;
    let list = source.get(start..).unwrap_or_default();
    let list = list.split("\n  )").next().unwrap_or_default();
    let (_, list) = list.split_once("= Set(").context("no list of rules")?;
    let texts: Vec<_> = list.split('"').skip(1).step_by(2).collect();
    let size = if list.contains("(\"") { 2 } else { 1 };
    Ok(texts.chunks(size).map(|parts| parts.join(": ")).collect())
}

fn rule_name(rule: &Value) -> Result<String> {
    match rule {
        Value::String(name) => Ok(name.clone()),
        Value::Array(parts) => {
            let parts: Option<Vec<_>> = parts.iter().map(Value::as_str).collect();
            Ok(parts.context("a rule is not a text")?.join(": "))
        }
        _ => bail!("{rule} is not a rule"),
    }
}

/// Replaces the wrappers of the trace format: numbers, sets, and tuples.
fn simplify(value: &Value) -> Result<Value> {
    Ok(match value {
        Value::Object(map) => {
            if let Some(number) = map.get("#bigint") {
                json!(number.as_str().context("not a number")?.parse::<i64>()?)
            } else if let Some(list) = map.get("#set").or_else(|| map.get("#tup")) {
                simplify(list)?
            } else {
                let entries = map.iter().map(|(key, value)| {
                    let value = simplify(value)?;
                    Ok((key.clone(), value))
                });
                Value::Object(entries.collect::<Result<_>>()?)
            }
        }
        Value::Array(list) => Value::Array(list.iter().map(simplify).collect::<Result<_>>()?),
        other => other.clone(),
    })
}

fn array(value: &Value) -> Result<&Vec<Value>> {
    value
        .as_array()
        .with_context(|| format!("{value} is not a list"))
}

fn pipeline_case(state: &Value) -> Result<Option<Value>> {
    let runs = array(&state["runs"])?;
    if state["phase"]["tag"] != "Ready" || runs.is_empty() {
        return Ok(None);
    }
    let mut definition = "proj=pipeline".to_owned();
    for step in array(&state["program"])? {
        let component = &step["kind"]["value"];
        definition += " step ";
        definition += &match step["kind"]["tag"].as_str() {
            Some("Swap") => "proj=axisswap order=2,1".to_owned(),
            Some("Negate") => "proj=axisswap order=-1,2".to_owned(),
            Some("SetX") => "proj=set v_1=3".to_owned(),
            Some("Check") => "proj=longlat".to_owned(),
            Some("Push") => format!("proj=push v_{component}"),
            Some("Pop") => format!("proj=pop v_{component}"),
            _ => bail!("unknown step {step}"),
        };
        if step["isInverted"] == true {
            definition += " inv";
        }
        definition += match step["skips"].as_str() {
            Some("forward") => " omit_fwd",
            Some("inverse") => " omit_inv",
            _ => "",
        };
    }
    let point = |point: &Value| json!([point["x"], point["y"]]);
    let runs = runs.iter().map(|run| {
        let result = &run["result"];
        json!({
            "forward": run["isForward"],
            "start": point(&run["start"]),
            "result": if result["tag"] == "Failed" { Value::Null } else { point(&result["value"]) },
        })
    });
    let runs: Vec<_> = runs.collect();
    Ok(Some(json!({"definition": definition, "runs": runs})))
}

fn choice_case(state: &Value) -> Result<Option<Value>> {
    let outcome = &state["outcome"];
    if outcome["tag"] == "Open" {
        return Ok(None);
    }
    Ok(Some(json!({
        "only_best": state["mode"]["tag"] == "Best",
        "candidates": state["candidates"],
        "tried": state["tried"],
        "chosen": if outcome["tag"] == "Chosen" { &outcome["value"] } else { &Value::Null },
    })))
}

fn cache_case(state: &Value) -> Result<Option<Value>> {
    // A run that stops during a load cannot be replayed.
    if !array(&state["open"])?.is_empty() {
        return Ok(None);
    }
    let kept = array(&state["blocks"])?.iter();
    let kept: Vec<_> = kept
        .map(|block| json!([block["key"], block["load"]]))
        .collect();
    Ok(Some(json!({
        "limit": state["limit"],
        "events": state["events"],
        "kept": kept,
    })))
}

fn remote_case(state: &Value) -> Result<Option<Value>> {
    if state["points"].as_array().is_none_or(Vec::is_empty) || state["position"] != 0 {
        return Ok(None);
    }
    let points = array(&state["points"])?.iter();
    let points: Vec<_> = points
        .map(|point| json!({"result": point["result"], "opens": point["opens"]}))
        .collect();
    Ok(Some(json!({
        "fails_after_change": state["failsAfterChange"],
        "changes": state["changes"],
        "points": points,
    })))
}

fn batch_case(state: &Value) -> Result<Option<Value>> {
    if state["phase"] != "done" && state["phase"] != "error" {
        return Ok(None);
    }
    let states = array(&state["states"]["#map"])?.iter();
    let states = states.map(|pair| Ok((text(&pair[0])?, pair[1].clone())));
    let mut case = json!({"states": states.collect::<Result<serde_json::Map<_, _>>>()?});
    for name in [
        "backend", "fallback", "points", "obstacle", "asked", "reason", "writers",
    ] {
        case[name] = state[name].clone();
    }
    Ok(Some(case))
}

fn gie_case(state: &Value) -> Result<Option<Value>> {
    if state["checks"] == 0 {
        return Ok(None);
    }
    Ok(Some(json!({
        "commands": state["commands"],
        "succeeded": state["succeeded"],
        "failed": state["failed"],
        "skipped": state["skipped"],
        "skips_all": state["skipsAll"],
    })))
}

fn text(value: &Value) -> Result<String> {
    let text = value.as_str();
    Ok(text
        .with_context(|| format!("{value} is not a text"))?
        .to_owned())
}
