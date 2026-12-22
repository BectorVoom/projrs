//! WKT, PROJJSON, and PROJ strings from upstream's unit tests, for `cargo xtask gen-reference`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};

/// Formats that the driver writes.
const FORMATS: [&str; 7] = [
    "WKT2:2015",
    "WKT2:2015_SIMPLIFIED",
    "WKT2:2019",
    "WKT2:2019_SIMPLIFIED",
    "WKT1:GDAL",
    "WKT1:ESRI",
    "PROJJSON",
];

/// Stands for the name of a test if a text is in another function.
const OUTSIDE_TESTS: &str = "-";

const HEADER: &str = "\
# Texts from upstream's unit tests and from text_samples.txt, and what upstream makes
# of them.
# Each sample has three lines: the tests, or - for other functions, the text, and
# the results.
# In the text, \\n is a new line and \\\\ is a backslash.
# The results are 1 if the strict reader accepts the text, else 0, then the start
# of the SHA-256 of WKT2:2015, its simplified form, WKT2:2019, its simplified
# form, WKT1 of GDAL, WKT1 of Esri, and PROJJSON. They are - if upstream cannot
# write it.
";

/// Finds string literals that look like WKT, PROJJSON, or a CRS as a PROJ string, with the tests that contain them.
#[must_use]
pub fn find_samples(source: &str) -> Vec<(String, Vec<String>)> {
    let mut samples: Vec<(String, Vec<String>)> = Vec::new();
    let mut places = BTreeMap::new();
    let mut test = OUTSIDE_TESTS.to_owned();
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        if let Some(after) = skip_comment(rest) {
            rest = after;
        } else if let Some(after) = rest.strip_prefix("\n}") {
            OUTSIDE_TESTS.clone_into(&mut test);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("R\"(") {
            rest = after.split_once(")\"").map_or("", |(_, after)| after);
        } else if let Some(after) = rest.strip_prefix("TEST(") {
            let (name, after) = after.split_once(')').unwrap_or((after, ""));
            test = name.split(',').map(str::trim).collect::<Vec<_>>().join(".");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("'\"'") {
            rest = after;
        } else if first == '"' {
            let (text, after) = read_literals(rest);
            rest = after;
            if let Some(text) = text.filter(|text| {
                looks_like_wkt(text) || looks_like_json(text) || looks_like_proj_string(text)
            }) {
                let place = *places.entry(text.clone()).or_insert_with(|| {
                    samples.push((text, Vec::new()));
                    samples.len() - 1
                });
                if let Some((_, tests)) = samples.get_mut(place)
                    && !tests.contains(&test)
                {
                    tests.push(test.clone());
                }
            }
        } else {
            rest = rest.get(first.len_utf8()..).unwrap_or_default();
        }
    }
    samples
}

fn skip_comment(text: &str) -> Option<&str> {
    if let Some(after) = text.strip_prefix("//") {
        return Some(after.split_once('\n').map_or("", |(_, after)| after));
    }
    let after = text.strip_prefix("/*")?;
    Some(after.split_once("*/").map_or("", |(_, after)| after))
}

/// Reads a string literal and those that directly follow it. The text is `None`
/// if it is not UTF-8.
fn read_literals(source: &str) -> (Option<String>, &str) {
    let mut bytes = Vec::new();
    let mut rest = source;
    while let Some(after) = rest.strip_prefix('"') {
        let mut after = after.bytes().enumerate();
        let mut length = 1;
        while let Some((index, byte)) = after.next() {
            length = index + 2;
            match byte {
                b'"' => break,
                b'\\' => {
                    let Some((_, escaped)) = after.next() else {
                        break;
                    };
                    match escaped {
                        b'n' => bytes.push(b'\n'),
                        b't' => bytes.push(b'\t'),
                        b'x' => {
                            let digits = after.by_ref().take(2).map(|(_, digit)| digit);
                            let digits = String::from_utf8(digits.collect()).unwrap_or_default();
                            bytes.extend(u8::from_str_radix(&digits, 16));
                        }
                        other => bytes.push(other),
                    }
                }
                other => bytes.push(other),
            }
        }
        rest = rest.get(length..).unwrap_or_default().trim_start();
        while let Some(after) = skip_comment(rest) {
            rest = after.trim_start();
        }
    }
    (String::from_utf8(bytes).ok(), rest)
}

fn looks_like_json(text: &str) -> bool {
    text.trim_start().starts_with('{') && text.contains("\"type\"")
}

fn looks_like_proj_string(text: &str) -> bool {
    let is_other = text.contains(['[', '{', '\n']);
    !is_other && text.contains("proj=") && text.contains("type=crs")
}

fn looks_like_wkt(text: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let text = text.trim_start();
    let rest = text.trim_start_matches(is_word);
    rest.len() < text.len() && rest.trim_start().starts_with(['[', '(']) && rest.contains('[')
}

/// Reads texts from a file with a name and a text in each entry.
fn additional_samples(source: &str) -> Vec<(String, Vec<String>)> {
    let lines: Vec<&str> = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let (entries, _) = lines.as_chunks::<2>();
    let unescape = |text: &str| {
        let parts = text.split("\\\\").map(|part| part.replace("\\n", "\n"));
        parts.collect::<Vec<_>>().join("\\")
    };
    entries
        .iter()
        .map(|[name, text]| (unescape(text), vec![(*name).to_owned()]))
        .collect()
}

/// Runs the driver and writes the WKT, the PROJJSON, and the PROJ strings of each file with tests, and
/// of `additional`, to a file each.
///
/// # Errors
/// Returns an error if the driver fails or a file cannot be written.
pub fn generate(
    tests: &Path,
    additional: &Path,
    directory: &Path,
    texts: &Path,
    mut driver: impl FnMut() -> Command,
) -> Result<()> {
    if texts.exists() {
        fs::remove_dir_all(texts)?;
    }
    fs::create_dir_all(texts)?;
    fs::create_dir_all(directory)?;
    let mut paths = fs::read_dir(tests)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<Vec<_>>>()?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "cpp"));
    paths.sort();
    paths.push(additional.to_owned());
    for path in paths {
        let name = path.file_stem().and_then(|name| name.to_str());
        let name = name.context("file name is not UTF-8")?;
        let source =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let samples = if path == additional {
            additional_samples(&source)
        } else {
            find_samples(&source)
        };
        let (json, others): (Vec<_>, Vec<_>) = samples
            .into_iter()
            .partition(|(text, _)| looks_like_json(text));
        let (proj, wkt): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|(text, _)| looks_like_proj_string(text));
        for (name, samples) in [
            (name.to_owned(), wkt),
            (format!("{name}_json"), json),
            (format!("{name}_proj"), proj),
        ] {
            if samples.is_empty() {
                continue;
            }
            let results = run(driver(), &samples)?;
            let (body, full) = describe(&samples, &results)?;
            fs::write(directory.join(format!("{name}.txt")), body)?;
            fs::write(texts.join(format!("{name}.txt")), full)?;
            eprintln!("{name}: {} samples", samples.len());
        }
    }
    Ok(())
}

/// The file for the repository, and one with all texts in full.
fn describe(
    samples: &[(String, Vec<String>)],
    results: &[Vec<String>],
) -> Result<(String, String)> {
    let mut body = HEADER.to_owned();
    let mut full = String::new();
    for ((text, tests), results) in samples.iter().zip(results) {
        let escaped = text.replace('\\', "\\\\").replace('\n', "\\n");
        write!(body, "\n{}\n{escaped}\n", tests.join(" "))?;
        writeln!(full, "{}\n{escaped}", tests.join(" "))?;
        let (strict, written) = results.split_first().context("no results")?;
        write!(body, "{strict}")?;
        for (format, text) in FORMATS.iter().zip(written) {
            write!(body, " {}", short_hash(text)?)?;
            writeln!(full, "  {format}: {text}")?;
        }
        body.push('\n');
    }
    Ok((body, full))
}

fn short_hash(text: &str) -> Result<String> {
    if text.is_empty() {
        return Ok("-".to_owned());
    }
    let mut hash = String::new();
    for byte in Sha256::digest(text).iter().take(8) {
        write!(hash, "{byte:02x}")?;
    }
    Ok(hash)
}

/// Sends the texts to the driver. Each one gives 1 + [`FORMATS`] fields.
fn run(mut driver: Command, samples: &[(String, Vec<String>)]) -> Result<Vec<Vec<String>>> {
    let mut child = driver
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot start podman")?;
    let mut input = child.stdin.take().context("no standard input")?;
    let texts: String = samples
        .iter()
        .map(|(text, _)| format!("{text}\0"))
        .collect();
    // A separate thread, so that full pipes cannot block both sides.
    let writer = std::thread::spawn(move || input.write_all(texts.as_bytes()));
    let output = child.wait_with_output()?;
    ensure!(output.status.success(), "the text driver failed");
    match writer.join() {
        Ok(result) => result?,
        Err(_) => bail!("the writer thread panicked"),
    }
    let output = String::from_utf8(output.stdout)?;
    let fields: Vec<String> = output.split_terminator('\0').map(str::to_owned).collect();
    let results: Vec<Vec<String>> = fields
        .chunks(1 + FORMATS.len())
        .map(<[String]>::to_vec)
        .collect();
    ensure!(
        fields.len() == samples.len() * (1 + FORMATS.len()),
        "expected {} results, got {}",
        samples.len(),
        results.len()
    );
    Ok(results)
}
