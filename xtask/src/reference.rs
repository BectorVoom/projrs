//! `cargo xtask gen-reference` and `verify-reference`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::reference_inputs::{Case, Point};
use crate::{operation_texts, output, repository_root, run, searches, text_samples};

const IMAGE: &str = "localhost/projrs-reference";
const REFERENCE_DIRECTORY: &str = "tests/data/reference";
const MANIFEST: &str = "tests/data/MANIFEST.json";
/// The pairs of CRSs whose operations upstream lists.
const CRS_PAIRS: &str = "tests/data/crs_pairs.txt";
/// The same with coordinate epochs.
const EPOCH_PAIRS: &str = "tests/data/epoch_pairs.txt";
/// The lists of pairs, with the start of the names of the files for them and
/// the number of these files, so that tests can share the work.
const PAIR_LISTS: [(&str, &str, usize); 2] = [(CRS_PAIRS, "part", 4), (EPOCH_PAIRS, "epochs", 2)];
/// Full CRS texts, for finding differences. Too large for the repository.
const CRS_TEXT_DIRECTORY: &str = "target/reference-build/crs";
/// The texts of the operations in the database, for finding differences.
const OPERATION_TEXT_DIRECTORY: &str = "target/reference-build/operations";
/// What upstream makes of the texts in its unit tests, for finding differences.
const SAMPLE_DIRECTORY: &str = "target/reference-build/text";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    case: Vec<Case>,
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

    let cases = read_cases(&root)?;
    let directory = root.join(REFERENCE_DIRECTORY);
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir_all(&directory)?;
    let build_information = drive(&root, "driver", "V\n")?.trim().to_owned();
    generate_all(&root, &cases, jobs)?;
    generate_tiff_files(&root)?;
    generate_crs(&root, "EPSG")?;
    generate_pairs(&root)?;
    operation_texts::generate(
        &directory.join("operations"),
        &root.join(OPERATION_TEXT_DIRECTORY),
        || container(&root, "/build:ro"),
    )?;
    searches::generate(&directory.join("searches"), || {
        container(&root, "/build:ro")
    })?;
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

/// Regenerates the files of some cases, and leaves all others alone.
///
/// # Errors
/// Returns an error if no case has one of these starts of its id, or if one fails.
pub fn generate_cases(prefixes: &[String], jobs: usize) -> Result<()> {
    let root = repository_root();
    let mut cases = read_cases(&root)?;
    for prefix in prefixes {
        ensure!(
            cases.iter().any(|case| case.id.starts_with(prefix)),
            "no case starts with `{prefix}`"
        );
    }
    cases.retain(|case| prefixes.iter().any(|prefix| case.id.starts_with(prefix)));
    generate_all(&root, &cases, jobs)?;
    let path = root.join(MANIFEST);
    let mut manifest: Manifest = serde_json::from_str(&fs::read_to_string(&path)?)?;
    manifest.files = file_hashes(&root.join(REFERENCE_DIRECTORY))?;
    fs::write(path, serde_json::to_string_pretty(&manifest)? + "\n")?;
    Ok(())
}

/// Generates the files of all these cases, some at the same time.
fn generate_all(root: &Path, cases: &[Case], jobs: usize) -> Result<()> {
    let size = cases.len().div_ceil(jobs.max(1)).max(1);
    std::thread::scope(|scope| {
        let threads: Vec<_> = cases
            .chunks(size)
            .map(|chunk| {
                scope.spawn(move || chunk.iter().try_for_each(|case| generate_case(root, case)))
            })
            .collect();
        threads.into_iter().try_for_each(|thread| {
            thread
                .join()
                .unwrap_or_else(|_| Err(anyhow!("a thread failed")))
        })
    })
}

/// All cases, sorted by id.
fn read_cases(root: &Path) -> Result<Vec<Case>> {
    let mut cases = Vec::new();
    for entry in fs::read_dir(root.join("tests/equivalence/cases"))? {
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
    Ok(cases)
}

/// Writes the results of upstream for one case, in both directions.
fn generate_case(root: &Path, case: &Case) -> Result<()> {
    let directory = root.join(REFERENCE_DIRECTORY);
    let dimensions = case.dimensions();
    let forward = case
        .forward_inputs()
        .with_context(|| format!("bad case `{}`", case.id))?;
    let forward_results = evaluate(root, 'F', &case.definition, &forward, dimensions)?;
    let inverse = case.inverse_inputs(&forward_results);
    let inverse_results = evaluate(root, 'I', &case.definition, &inverse, dimensions)?;
    for (direction, tolerance, inputs, results) in [
        ("forward", "closed-form", &forward, &forward_results),
        ("inverse", "iterative", &inverse, &inverse_results),
    ] {
        let mut text = format!(
            "# definition: {}\n# direction: {direction}\n# tolerance: {tolerance}\n",
            case.definition
        );
        for (input, result) in inputs.iter().zip(results) {
            writeln!(text, "{} {result}", hexadecimal(input, dimensions))?;
        }
        fs::write(directory.join(format!("{}.{direction}.txt", case.id)), text)?;
    }
    eprintln!(
        "{}: {} forward, {} inverse points",
        case.id,
        forward.len(),
        inverse.len()
    );
    Ok(())
}

/// Writes GeoTIFF grids with all supported kinds of blocks, which upstream's test files
/// do not have.
fn generate_tiff_files(root: &Path) -> Result<()> {
    let written = root.join("target/reference-build/tiff");
    fs::create_dir_all(&written)?;
    run(container(root, "/build").args(["/build/tiff_writer", "/build/tiff"]))?;
    let directory = root.join(REFERENCE_DIRECTORY).join("tiff");
    fs::create_dir_all(&directory)?;
    for entry in fs::read_dir(&written)? {
        let entry = entry?;
        fs::copy(entry.path(), directory.join(entry.file_name()))?;
    }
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

/// Writes what upstream finds between fixed pairs of CRSs: the operations, and
/// some points that they transform.
fn generate_pairs(root: &Path) -> Result<()> {
    let mut parts = Vec::new();
    let mut count = 0;
    for (list, prefix, files) in PAIR_LISTS {
        let text = fs::read_to_string(root.join(list))?;
        let pairs: Vec<&str> = text.lines().filter(|line| !line.starts_with('#')).collect();
        count += pairs.len();
        for (name, program) in [("plans", "plan_driver"), ("transforms", "transform_driver")] {
            let directory = root.join(REFERENCE_DIRECTORY).join(name);
            fs::create_dir_all(&directory)?;
            for part in 0..files {
                let mut commands = String::new();
                for pair in pairs.iter().skip(part).step_by(files) {
                    writeln!(commands, "{pair}")?;
                }
                let path = directory.join(format!("{prefix}-{}.txt", part + 1));
                parts.push((path, program, commands));
            }
        }
    }
    // Upstream needs a few seconds for each part.
    std::thread::scope(|scope| {
        let threads: Vec<_> = parts
            .iter()
            .map(|(path, program, commands)| {
                scope.spawn(move || -> Result<()> {
                    Ok(fs::write(path, drive(root, program, commands)?)?)
                })
            })
            .collect();
        threads
            .into_iter()
            .try_for_each(|thread| match thread.join() {
                Ok(result) => result,
                Err(_) => bail!("a thread panicked"),
            })
    })?;
    eprintln!("{count} CRS pairs");
    Ok(())
}

pub(crate) fn hash(bytes: &[u8]) -> Result<String> {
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

/// Transforms points with upstream PROJ. Returns one output line per point.
fn evaluate(
    root: &Path,
    direction: char,
    definition: &str,
    points: &[Point],
    dimensions: usize,
) -> Result<Vec<String>> {
    let command = if dimensions == 2 { 'P' } else { 'Q' };
    let mut commands = format!("{direction} {definition}\n");
    for point in points {
        writeln!(commands, "{command} {}", hexadecimal(point, dimensions))?;
    }
    let results: Vec<String> = drive(root, "driver", &commands)?
        .lines()
        .map(str::to_owned)
        .collect();
    ensure!(
        results.len() == points.len(),
        "expected {} results, got {}",
        points.len(),
        results.len()
    );
    Ok(results)
}

fn hexadecimal(point: &Point, dimensions: usize) -> String {
    // One spelling for NaN, as in the driver.
    let bits = |value: &f64| {
        if value.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            value.to_bits()
        }
    };
    let words = point.iter().take(dimensions);
    let words: Vec<_> = words.map(|value| format!("{:016x}", bits(value))).collect();
    words.join(" ")
}

/// Sends commands to the driver and returns its output.
fn drive(root: &Path, program: &str, commands: &str) -> Result<String> {
    let mut child = container(root, "/build:ro")
        .arg(format!("/build/{program}"))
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
        "PROJ_DATA=/build/proj/data:/src/data:/grids",
    ]);
    for (source, target) in [
        ("PROJ", "/src:ro"),
        ("xtask/reference-driver", "/driver:ro"),
        ("tests/data/grids", "/grids:ro"),
        ("target/reference-build", build_mount),
    ] {
        command
            .arg("--volume")
            .arg(format!("{}:{target}", root.join(source).display()));
    }
    command.arg(IMAGE);
    command
}
