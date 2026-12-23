// Upstream: PROJ/test/cli/test_projsync.sh

//! Runs `projsync` as upstream's shell test does. A server on this machine
//! stands for `cdn.proj.org`, with a few files under upstream's names.

#![allow(clippy::unwrap_used)]

mod data_directory;

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use data_directory::data_directory;

/// The names, sources, areas, and geometries of the files of the server.
const FILES: &[(&str, &str, &str, &str)] = &[
    ("at_bev_README.txt", "at_bev", "", ""),
    ("fr_ign_README.txt", "fr_ign", "", ""),
    (
        "fr_ign_ntf_r93.tif",
        "fr_ign",
        "France",
        r#"{"type":"Polygon","coordinates":[[[-5.5,41],[10,41],[10,52],[-5.5,52],[-5.5,41]]]}"#,
    ),
    (
        "us_nga_egm96_15.tif",
        "us_nga",
        "World",
        r#"{"type":"Polygon","coordinates":[[[-180,-90],[180,-90],[180,90],[-180,90],[-180,-90]]]}"#,
    ),
    (
        "nz_linz_nzgeoid2009.tif",
        "nz_linz",
        "New Zealand",
        r#"{"type":"Polygon","coordinates":[[[160,-55],[180,-55],[180,-25],[160,-25],[160,-55]]]}"#,
    ),
    (
        "us_noaa_alaska.tif",
        "us_noaa",
        "USA - Alaska",
        r#"{"type":"MultiPolygon","coordinates":[[[[-180,47],[-128,47],[-128,73],[-180,73],[-180,47]]],[[[172,47],[180,47],[180,73],[172,73],[172,47]]]]}"#,
    ),
    (
        "au_ga_AGQG.tif",
        "au_ga",
        "Australia",
        r#"{"type":"Polygon","coordinates":[[[93,-61],[174,-61],[174,-8],[93,-8],[93,-61]]]}"#,
    ),
];

/// The content of each file except the index.
const CONTENT: &[u8] = b"not really a grid";

fn index() -> String {
    let features: Vec<String> = FILES
        .iter()
        .map(|(name, source, area, geometry)| {
            let area = if area.is_empty() {
                String::new()
            } else {
                format!(r#""area_of_use":"{area}","#)
            };
            let geometry = if geometry.is_empty() {
                "null"
            } else {
                geometry
            };
            let size = if geometry == "null" {
                String::new()
            } else {
                format!(r#","file_size":{}"#, CONTENT.len())
            };
            format!(
                r#"{{"type":"Feature","properties":{{"name":"{name}",{area}"source_id":"{source}"{size}}},"geometry":{geometry}}}"#
            )
        })
        .collect();
    format!(
        "{{\"type\":\"FeatureCollection\",\"features\":[\n{}\n]}}\n",
        features.join(",\n")
    )
}

/// An HTTP server on this machine that knows ranges.
struct Server {
    url: String,
    stop: Arc<AtomicBool>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let is_stopped = Arc::clone(&stop);
        thread::spawn(move || {
            while !is_stopped.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => answer(stream),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => return,
                }
            }
        });
        Self { url, stop }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn answer(mut stream: TcpStream) {
    stream.set_nonblocking(false).unwrap();
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut request = Vec::new();
    let mut chunk = [0; 4096];
    while !request.windows(4).any(|end| end == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(read) => request.extend_from_slice(&chunk[..read]),
        }
    }
    let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
    let path = request.split_whitespace().nth(1).unwrap_or_default();
    let name = path.trim_start_matches('/');
    let content = if name == "files.geojson" {
        Some(index().into_bytes())
    } else {
        FILES
            .iter()
            .any(|file| file.0.eq_ignore_ascii_case(name))
            .then(|| CONTENT.to_vec())
    };
    let Some(content) = content else {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    let range = request
        .lines()
        .find_map(|line| line.strip_prefix("range: bytes="))
        .and_then(|range| range.trim().split_once('-'));
    let size = content.len();
    let (status, start, end) = match range {
        Some((start, end)) => {
            let start: usize = start.parse().unwrap();
            let end: usize = end.parse().unwrap_or(size);
            ("206 Partial Content", start, (end + 1).min(size))
        }
        None => ("200 OK", 0, size),
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{size}\r\n\
         Connection: close\r\n\r\n",
        end - start,
        end - 1
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&content[start..end]);
}

/// What the program wrote and returned.
struct Run {
    code: Option<i32>,
    output: String,
    errors: String,
}

struct Setup {
    server: Server,
    folder: tempfile::TempDir,
}

impl Setup {
    fn new() -> Self {
        Self {
            server: Server::start(),
            folder: tempfile::tempdir().unwrap(),
        }
    }

    fn user_directory(&self) -> std::path::PathBuf {
        self.folder.path().join("tmp_user_writable_directory")
    }

    fn run(&self, arguments: &[&str]) -> Run {
        let result = Command::new(env!("CARGO_BIN_EXE_projsync"))
            .args(arguments)
            .current_dir(self.folder.path())
            .env_clear()
            // Windows needs a few of its own variables to start a program.
            .envs(std::env::vars().filter(|(name, _)| cfg!(windows) && !name.starts_with("PROJ")))
            .env("PROJ_DATA", data_directory("projsync_cases"))
            .env("PROJ_USER_WRITABLE_DIRECTORY", self.user_directory())
            .env("PROJ_NETWORK_ENDPOINT", &self.server.url)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
        Run {
            code: result.status.code(),
            output: text(result.stdout),
            errors: text(result.stderr),
        }
    }

    /// The output of a run that must work.
    fn output(&self, arguments: &[&str]) -> String {
        let run = self.run(arguments);
        assert_eq!(run.code, Some(0), "{arguments:?}: {}", run.errors);
        run.output
    }

    /// The names that a dry run would download.
    fn would_download(&self, arguments: &[&str]) -> Vec<String> {
        let output = self.output(&[arguments, &["--dry-run"]].concat());
        output
            .lines()
            .filter_map(|line| line.strip_prefix("Would download "))
            .map(|line| {
                let url = line.split("... (").next().unwrap();
                url.rsplit('/').next().unwrap().to_owned()
            })
            .collect()
    }
}

#[test]
fn files_are_listed() {
    let setup = Setup::new();
    let folder = setup.user_directory();
    let output = setup.output(&["--list-files", "--target-dir", folder.to_str().unwrap()]);
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[0], "filename,area_of_use,source_id,file_size");
    assert_eq!(lines[1], "at_bev_README.txt,,at_bev,0");
    assert_eq!(lines[3], "fr_ign_ntf_r93.tif,France,fr_ign,17");
    assert_eq!(lines.len(), FILES.len() + 1);
    // The list of parts of remote files has another name than upstream's.
    assert!(folder.join("projrs_cache.db").is_file());
    assert_eq!(
        fs::read_to_string(folder.join("files.geojson")).unwrap(),
        index()
    );
}

#[test]
fn files_are_selected() {
    let setup = Setup::new();
    let all: Vec<&str> = FILES.iter().map(|file| file.0).collect();
    assert_eq!(setup.would_download(&["--all"]), all);
    assert_eq!(
        setup.would_download(&["--source-id", "fr_ign"]),
        ["fr_ign_README.txt", "fr_ign_ntf_r93.tif"]
    );
    assert_eq!(
        setup.would_download(&["--area-of-use", "France"]),
        ["fr_ign_ntf_r93.tif"]
    );
    // A file without geometry is in no area.
    assert_eq!(
        setup.would_download(&["--bbox", "2,49,3,50"]),
        ["fr_ign_ntf_r93.tif", "us_nga_egm96_15.tif"]
    );
    assert_eq!(
        setup.would_download(&["--bbox", "2,49,3,50", "--exclude-world-coverage"]),
        ["fr_ign_ntf_r93.tif"]
    );
    for bbox in ["170,-90,-170,90", "170,-90,190,90", "-190,-90,-170,90"] {
        let found = setup.would_download(&["--bbox", bbox, "--exclude-world-coverage"]);
        assert!(found.contains(&"us_noaa_alaska.tif".to_owned()), "{bbox}");
        assert!(
            found.contains(&"nz_linz_nzgeoid2009.tif".to_owned()),
            "{bbox}"
        );
    }
    assert_eq!(
        setup.would_download(&[
            "--bbox",
            "-10,40,15,55",
            "--spatial-test",
            "Contains",
            "--exclude-world-coverage"
        ]),
        ["fr_ign_ntf_r93.tif"]
    );
    let none = setup.would_download(&["--bbox", "0,45,1,46", "--spatial-test", "contains"]);
    assert_eq!(none, Vec::<String>::new());
}

#[test]
fn unknown_values_are_reported() {
    let setup = Setup::new();
    for (option, known) in [
        ("--source-id", "  at_bev\n  au_ga\n  fr_ign\n"),
        ("--area-of-use", "  Australia\n  France\n"),
        ("--file", "  at_bev_README.txt\n  au_ga_AGQG.tif\n"),
    ] {
        let run = setup.run(&[option, "non_existing", "--dry-run"]);
        assert_eq!(run.code, Some(1), "{option}");
        let start = format!(
            "Warning: 'non_existing' is a unknown value for {option}.\nKnown values are:\n{known}"
        );
        assert!(run.errors.starts_with(&start), "{}", run.errors);
    }
}

#[test]
fn a_file_is_downloaded_once() {
    let setup = Setup::new();
    let url = format!("{}/fr_ign_ntf_r93.tif", setup.server.url);
    let file = setup.user_directory().join("fr_ign_ntf_r93.tif");
    let head = format!(
        "Downloading from {} into {}\n",
        setup.server.url,
        setup.user_directory().display()
    );

    let output = setup.output(&["--file", "ntf_r93"]);
    assert_eq!(
        output,
        format!("{head}Total to download: 17 bytes\nDownloading {url}... (1 / 1)\n")
    );
    assert_eq!(fs::read(&file).unwrap(), CONTENT);

    let output = setup.output(&["--file", "ntf_r93"]);
    assert_eq!(output, format!("{head}{url} already downloaded.\n"));
    assert_eq!(setup.output(&["--file", "ntf_r93", "--quiet"]), "");
}

#[test]
fn the_folder_and_the_server_can_be_given() {
    let setup = Setup::new();
    let endpoint = format!("{}/", setup.server.url);
    let output = setup.output(&[
        "--endpoint",
        &endpoint,
        "--target-dir",
        "there/",
        "--file",
        "at_bev",
    ]);
    assert!(
        output.starts_with(&format!(
            "Downloading from {} into there\n",
            setup.server.url
        )),
        "{output}"
    );
    assert!(
        setup
            .folder
            .path()
            .join("there/at_bev_README.txt")
            .is_file()
    );

    let run = setup.run(&["--endpoint", "http://127.0.0.1:1", "--all"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.errors, "Cannot download files.geojson\n");
}

#[test]
fn files_of_other_versions_are_skipped() {
    let setup = Setup::new();
    let feature = |name: &str, extra: &str| {
        format!(
            r#"{{"type":"Feature","properties":{{"name":"{name}","area_of_use":"Australia","source_id":"au_ga","file_size":60878523{extra}}}}}"#
        )
    };
    let index = format!(
        r#"{{"type":"FeatureCollection","features":[{},{},{}]}}"#,
        feature("removed_in_1.7", r#","version_removed":"1.7""#),
        feature("added_in_99_99.tif", r#","version_added":"99.99""#),
        feature("without_version.tif", ""),
    );
    fs::write(setup.folder.path().join("dummy.geojson"), index).unwrap();
    let arguments = [
        "--source-id",
        "au_ga",
        "--dry-run",
        "--local-geojson-file",
        "dummy.geojson",
    ];

    let output = setup.output(&[&arguments[..], &["--verbose"]].concat());
    assert!(output.contains(
        "Skipping removed_in_1.7 as it is no longer useful starting with PROJ-data 1.7 and we are \
         targeting "
    ));
    assert!(output.contains(
        "Skipping added_in_99_99.tif as it is only useful starting with PROJ-data 99.99 and we \
         are targeting "
    ));
    assert!(output.contains("Total size to download: 58 MB\n"));
    assert!(output.contains(&format!(
        "Would download {}/without_version.tif... (1 / 1)\n",
        setup.server.url
    )));

    let output = setup.output(&[&arguments[..], &["--no-version-filtering"]].concat());
    assert!(output.contains("(3 / 3)"), "{output}");
}

#[test]
fn wrong_command_lines_and_indexes_end_the_program() {
    let setup = Setup::new();
    for (arguments, start) in [
        (&[][..], "At least one of --list-files, "),
        (&["--unknown"][..], "usage: projsync \n"),
        (&["--file"][..], "usage: projsync \n"),
        (
            &["--bbox", "1,2,3"][..],
            "Incorrect number of values for option --bbox: 1,2,3\nusage:",
        ),
        (
            &["--bbox", "1,2,3,x"][..],
            "Invalid value for option --bbox: 1,2,3,x, non double value\nusage:",
        ),
        (
            &["--spatial-test", "x"][..],
            "Unrecognized value for option --spatial-test: x\nusage:",
        ),
        (
            &["--all", "--local-geojson-file", "none"][..],
            "Cannot open none\n",
        ),
    ] {
        let run = setup.run(arguments);
        assert_eq!(run.code, Some(1), "{arguments:?}");
        assert!(run.errors.starts_with(start), "{}", run.errors);
    }
    let deep = "[".repeat(200);
    for (index, message) in [
        ("{}", "Error: no features member\n"),
        (deep.as_str(), "Error: Too deep nesting in JSON content\n"),
    ] {
        fs::write(Path::new(setup.folder.path()).join("index"), index).unwrap();
        let run = setup.run(&["--all", "--local-geojson-file", "index"]);
        assert_eq!(run.errors, message);
    }
}
