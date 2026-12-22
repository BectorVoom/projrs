//! `cargo xtask gen-reference` and `verify-reference`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::{output, repository_root, run, text_samples};

const IMAGE: &str = "localhost/projrs-reference";
const REFERENCE_DIRECTORY: &str = "tests/data/reference";
const MANIFEST: &str = "tests/data/MANIFEST.json";
/// Full CRS texts, for finding differences. Too large for the repository.
const CRS_TEXT_DIRECTORY: &str = "target/reference-build/crs";
/// What upstream makes of the texts in its unit tests, for finding differences.
const SAMPLE_DIRECTORY: &str = "target/reference-build/text";
/// Degrees to radians, with upstream's digits.
const DEG_TO_RAD: f64 = 0.017_453_292_519_943_296;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    case: Vec<Case>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    definition: String,
    longitude: Range,
    latitude: Range,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Range {
    start: f64,
    end: f64,
    count: u32,
}

impl Range {
    fn values(&self) -> impl Iterator<Item = f64> {
        let step = (self.end - self.start) / f64::from(self.count.max(2) - 1);
        (0..self.count).map(move |index| self.start + step * f64::from(index))
    }
}

/// Describes how the reference files were made.
#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct Manifest {
    /// Git tree of `PROJ/`.
    upstream_tree: String,
    /// Versions of PROJ, the compiler, and glibc.
    build: String,
    /// SHA-256 of each file, by path below `tests/data`.
    files: BTreeMap<String, String>,
}

/// Regenerates all reference files.
///
/// # Errors
/// Returns an error if the container, the build, or a case fails.
pub fn generate(jobs: usize) -> Result<()> {
    let root = repository_root();
    let build = root.join("target/reference-build");
    fs::create_dir_all(&build)?;
    run(Command::new("podman").args([
        "build",
        "--tag",
        IMAGE,
        "--file",
        "xtask/reference-driver/Containerfile",
        "xtask/reference-driver",
    ]))?;
    run(container(&root, "/build")
        .args(["sh", "/driver/build.sh"])
        .arg(jobs.to_string()))?;

    let mut cases = Vec::new();
    let case_directory = root.join("tests/equivalence/cases");
    for entry in fs::read_dir(&case_directory)? {
        let path = entry?.path();
        let file: CaseFile = toml::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("cannot parse {}", path.display()))?;
        cases.extend(file.case);
    }
    cases.sort_by(|a, b| a.id.cmp(&b.id));
    ensure!(
        cases.windows(2).all(|pair| pair[0].id != pair[1].id),
        "duplicate case id"
    );

    let directory = root.join(REFERENCE_DIRECTORY);
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir_all(&directory)?;
    let build_information = drive(&root, "V\n")?.trim().to_owned();
    for case in &cases {
        let forward = forward_inputs(case);
        let forward_results = evaluate(&root, 'F', &case.definition, &forward)?;
        let inverse = inverse_inputs(&forward_results);
        let inverse_results = evaluate(&root, 'I', &case.definition, &inverse)?;
        for (direction, tolerance, inputs, results) in [
            ("forward", "closed-form", &forward, &forward_results),
            ("inverse", "iterative", &inverse, &inverse_results),
        ] {
            let mut text = format!(
                "# definition: {}\n# direction: {direction}\n# tolerance: {tolerance}\n",
                case.definition
            );
            for (input, result) in inputs.iter().zip(results) {
                writeln!(text, "{} {result}", hexadecimal(*input))?;
            }
            fs::write(directory.join(format!("{}.{direction}.txt", case.id)), text)?;
        }
        eprintln!(
            "{}: {} forward, {} inverse points",
            case.id,
            forward.len(),
            inverse.len()
        );
    }
    generate_crs(&root, "EPSG")?;
    text_samples::generate(
        &root.join("PROJ/test/unit"),
        &root.join("tests/data/text_samples.txt"),
        &directory.join("text"),
        &root.join(SAMPLE_DIRECTORY),
        || {
            let mut driver = container(&root, "/build:ro");
            driver.arg("/build/text_driver");
            driver
        },
    )?;
    let manifest = Manifest {
        upstream_tree: upstream_tree()?,
        build: build_information,
        files: file_hashes(&directory)?,
    };
    fs::write(
        root.join(MANIFEST),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    Ok(())
}

/// Writes hashes of the WKT and PROJJSON text of every current CRS.
///
/// Each line holds a code and two SHA-256 values. A file covers 1,000 codes.
fn generate_crs(root: &Path, authority: &str) -> Result<()> {
    let output = container(root, "/build:ro")
        .args(["/build/crs_driver", "/build/proj/data/proj.db", authority])
        .output()
        .context("cannot start podman")?;
    ensure!(
        output.status.success(),
        "the CRS driver failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout)?;
    let fields: Vec<&str> = text.split_terminator('\0').collect();
    let (records, rest) = fields.as_chunks::<3>();
    ensure!(rest.is_empty(), "the CRS driver wrote an incomplete record");

    let texts = root.join(CRS_TEXT_DIRECTORY);
    if texts.exists() {
        fs::remove_dir_all(&texts)?;
    }
    fs::create_dir_all(&texts)?;
    let mut lines: BTreeMap<u32, BTreeMap<u32, String>> = BTreeMap::new();
    for [code, wkt, json] in records {
        ensure!(
            !wkt.is_empty() && !json.is_empty(),
            "{authority}:{code} has no WKT or PROJJSON"
        );
        fs::write(texts.join(format!("{authority}-{code}.wkt")), wkt)?;
        fs::write(texts.join(format!("{authority}-{code}.json")), json)?;
        let number: u32 = code
            .parse()
            .with_context(|| format!("{authority}:{code} is not a number"))?;
        let line = format!(
            "{code} {} {}\n",
            hash(wkt.as_bytes())?,
            hash(json.as_bytes())?
        );
        lines.entry(number / 1000).or_default().insert(number, line);
    }
    let directory = root.join(REFERENCE_DIRECTORY).join("crs");
    fs::create_dir_all(&directory)?;
    for (thousand, lines) in &lines {
        let name = format!("{}-{thousand:02}xxx.txt", authority.to_lowercase());
        let header = "# code, SHA-256 of WKT2:2019, SHA-256 of PROJJSON\n";
        let body: String = lines.values().map(String::as_str).collect();
        fs::write(directory.join(name), format!("{header}{body}"))?;
    }
    eprintln!("{authority}: {} CRS", records.len());
    Ok(())
}

fn hash(bytes: &[u8]) -> Result<String> {
    let mut text = String::new();
    for byte in Sha256::digest(bytes) {
        write!(text, "{byte:02x}")?;
    }
    Ok(text)
}

/// Checks the reference files against the manifest.
///
/// # Errors
/// Returns an error if a file differs, or upstream changed since generation.
pub fn verify() -> Result<()> {
    let root = repository_root();
    let manifest: Manifest = serde_json::from_str(&fs::read_to_string(root.join(MANIFEST))?)?;
    let files = file_hashes(&root.join(REFERENCE_DIRECTORY))?;
    let names: BTreeSet<_> = files.keys().chain(manifest.files.keys()).collect();
    let changed: Vec<_> = names
        .into_iter()
        .filter(|name| files.get(*name) != manifest.files.get(*name))
        .collect();
    ensure!(
        changed.is_empty(),
        "files differ from {MANIFEST}: {changed:?}"
    );
    ensure!(
        manifest.upstream_tree == upstream_tree()?,
        "PROJ changed since the references were made; run `cargo xtask gen-reference`"
    );
    Ok(())
}

fn upstream_tree() -> Result<String> {
    Ok(
        output(Command::new("git").args(["rev-parse", "HEAD:PROJ"]))?
            .trim()
            .to_owned(),
    )
}

fn file_hashes(directory: &Path) -> Result<BTreeMap<String, String>> {
    let mut hashes = BTreeMap::new();
    for entry in WalkDir::new(directory) {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path().strip_prefix(directory)?;
        let name = path
            .to_str()
            .context("file name is not UTF-8")?
            .replace('\\', "/");
        hashes.insert(format!("reference/{name}"), hash(&fs::read(entry.path())?)?);
    }
    Ok(hashes)
}

/// Forward inputs in radians.
fn forward_inputs(case: &Case) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = case
        .longitude
        .values()
        .flat_map(|longitude| {
            case.latitude
                .values()
                .map(move |latitude| [longitude, latitude])
        })
        .map(|point| point.map(|degrees| degrees * DEG_TO_RAD))
        .collect();
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    let special = [
        [0.0, 0.0],
        [0.0, 90.0],
        [0.0, -90.0],
        [10.0, 90.0],
        [10.0, -90.0],
        [180.0, 10.0],
        [-180.0, 10.0],
        [180.0 + 1e-9, 10.0],
        [190.0, 10.0],
        [-350.0, 10.0],
        [0.0, 90.0 + 1e-12],
        [0.0, 90.0 + 1e-9],
        [0.0, 91.0],
        [0.0, -91.0],
        [600.0, 0.0],
        [90.0, 0.0],
        [-90.0, 0.0],
        [93.0, 0.0],
        [89.999, 0.0],
        [1e-9, 1e-9],
        [inf, 0.0],
        [-inf, 0.0],
        [0.0, inf],
        [0.0, -inf],
        [inf, inf],
        [nan, 0.0],
        [0.0, nan],
        [nan, nan],
        [nan, inf],
    ];
    points.extend(special.map(|point| point.map(|degrees: f64| degrees * DEG_TO_RAD)));
    points
}

/// Inverse inputs in metres: finite forward results, then special points.
fn inverse_inputs(forward_results: &[String]) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = forward_results
        .iter()
        .filter_map(|line| {
            let mut values = line
                .split(' ')
                .map(|digits| u64::from_str_radix(digits, 16));
            let x = f64::from_bits(values.next()?.ok()?);
            let y = f64::from_bits(values.next()?.ok()?);
            (x.is_finite() && y.is_finite()).then_some([x, y])
        })
        .collect();
    let (inf, nan) = (f64::INFINITY, f64::NAN);
    points.extend([
        [0.0, 0.0],
        [1e7, 0.0],
        [-1e7, 0.0],
        [0.0, 1e7],
        [0.0, -1e7],
        [3e7, 3e7],
        [1e9, 0.0],
        [0.0, 1e9],
        [1e9, 1e9],
        [1e12, -1e12],
        [inf, 0.0],
        [-inf, 0.0],
        [0.0, inf],
        [0.0, -inf],
        [inf, inf],
        [nan, 0.0],
        [0.0, nan],
        [nan, nan],
        [nan, inf],
    ]);
    points
}

/// Transforms points with upstream PROJ. Returns one output line per point.
fn evaluate(
    root: &Path,
    direction: char,
    definition: &str,
    points: &[[f64; 2]],
) -> Result<Vec<String>> {
    let mut commands = format!("{direction} {definition}\n");
    for point in points {
        writeln!(commands, "P {}", hexadecimal(*point))?;
    }
    let results: Vec<String> = drive(root, &commands)?.lines().map(str::to_owned).collect();
    ensure!(
        results.len() == points.len(),
        "expected {} results, got {}",
        points.len(),
        results.len()
    );
    Ok(results)
}

fn hexadecimal([x, y]: [f64; 2]) -> String {
    // One spelling for NaN, as in the driver.
    let bits = |value: f64| {
        if value.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            value.to_bits()
        }
    };
    format!("{:016x} {:016x}", bits(x), bits(y))
}

/// Sends commands to the driver and returns its output.
fn drive(root: &Path, commands: &str) -> Result<String> {
    let mut child = container(root, "/build:ro")
        .arg("/build/driver")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot start podman")?;
    let mut input = child.stdin.take().context("no standard input")?;
    // A separate thread, so that full pipes cannot block both sides.
    let commands = commands.to_owned();
    let writer = std::thread::spawn(move || input.write_all(commands.as_bytes()));
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "the reference driver failed with {}",
        output.status
    );
    match writer.join() {
        Ok(result) => result?,
        Err(_) => bail!("the writer thread panicked"),
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// A `podman run` command with the standard mounts.
fn container(root: &Path, build_mount: &str) -> Command {
    let mut command = Command::new("podman");
    // Labels are disabled instead of changed, to leave the source tree alone.
    command.args([
        "run",
        "--rm",
        "--interactive",
        "--network=none",
        "--security-opt",
        "label=disable",
        "--env",
        "PROJ_DATA=/build/proj/data",
    ]);
    for (source, target) in [
        ("PROJ", "/src:ro"),
        ("xtask/reference-driver", "/driver:ro"),
        ("target/reference-build", build_mount),
    ] {
        command
            .arg("--volume")
            .arg(format!("{}:{target}", root.join(source).display()));
    }
    command.arg(IMAGE);
    command
}
