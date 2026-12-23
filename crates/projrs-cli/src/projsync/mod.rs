// Upstream: PROJ/src/apps/projsync.cpp

//! The program `projsync`, which downloads the grid files of the PROJ server.

mod options;
mod selection;

use std::path::PathBuf;

use projrs::{Context, ContextBuilder};
use serde_json::Value;

use crate::Streams;
use options::{Folder, Options};
use selection::{Selected, Selection};

/// Why the program ends before its end.
enum Done {
    /// The message is written, and the exit code is 1.
    Failed,
    /// A stream failed.
    Stream(std::io::Error),
}

impl From<std::io::Error> for Done {
    fn from(error: std::io::Error) -> Self {
        Self::Stream(error)
    }
}

/// Writes a line to standard error, after what is already on standard output.
fn warn(streams: &mut Streams<'_>, message: &str) -> std::io::Result<()> {
    streams.output.flush()?;
    writeln!(streams.errors, "{message}")
}

fn fail<T>(streams: &mut Streams<'_>, message: &str) -> Result<T, Done> {
    warn(streams, message)?;
    Err(Done::Failed)
}

/// Runs the program.
///
/// # Errors
/// Returns an error if a stream fails.
pub fn main(_name: &str, arguments: &[String], streams: &mut Streams<'_>) -> std::io::Result<u8> {
    if std::env::var_os("PROJ_LIB").is_some() && std::env::var_os("PROJ_DATA").is_none() {
        warn(
            streams,
            "DeprecationWarning: PROJ_LIB environment variable is deprecated, and will be \
             removed in a future release. You are encouraged to set PROJ_DATA instead.",
        )?;
    }
    match run(arguments, streams) {
        Ok(()) => Ok(0),
        Err(Done::Failed) => Ok(1),
        Err(Done::Stream(error)) => Err(error),
    }
}

/// The `share/proj` folder next to the program, or the first folder of
/// `PROJ_DATA`, which stands for the folder that upstream's build knows.
fn system_directory() -> Option<PathBuf> {
    let program = std::env::current_exe().ok();
    let share = program
        .as_deref()
        .and_then(std::path::Path::parent)
        .map(|folder| folder.join("../share/proj"))
        .filter(|folder| folder.exists());
    share.or_else(|| {
        let listed = std::env::var_os("PROJ_DATA")?;
        std::env::split_paths(&listed).find(|path| !path.as_os_str().is_empty())
    })
}

fn run(arguments: &[String], streams: &mut Streams<'_>) -> Result<(), Done> {
    let options = options::parse(arguments, streams)?;

    let mut builder = ContextBuilder::from_env().network(true);
    let target = match &options.folder {
        Folder::UserWritable => None,
        Folder::System => system_directory(),
        Folder::Given(path) => Some(PathBuf::from(path.strip_suffix('/').unwrap_or(path))),
    };
    if let Some(target) = &target {
        builder = builder.user_writable_directory(Some(target.clone()));
    }
    let context = builder.build();
    let settings = context.settings();
    let Some(target) = target.or_else(|| settings.user_writable_directory().map(PathBuf::from))
    else {
        return fail(streams, "Cannot determine the directory for downloads");
    };
    // A failure shows when a file is written.
    let _ = std::fs::create_dir_all(&target);

    let endpoint = options
        .endpoint
        .clone()
        .unwrap_or_else(|| settings.network().endpoint.clone());
    let endpoint = endpoint.strip_suffix('/').unwrap_or(&endpoint).to_owned();

    if !options.is_quiet && !options.lists_files {
        writeln!(
            streams.output,
            "Downloading from {endpoint} into {}",
            target.display()
        )?;
    }

    let index = read_index(&context, &options, &endpoint, streams)?;
    if options.lists_files {
        writeln!(streams.output, "filename,area_of_use,source_id,file_size")?;
    }
    let version = context.database_info("PROJ_DATA.VERSION").ok().flatten();
    let features = parse(&index, streams)?;
    let mut selection = Selection::new(&options, version);
    let selected = selection.select(&features, streams)?;
    download(&context, &options, &endpoint, &selected, streams)?;
    selection.check_values(streams)
}

/// The text of `files.geojson`.
fn read_index(
    context: &Context,
    options: &Options,
    endpoint: &str,
    streams: &mut Streams<'_>,
) -> Result<Vec<u8>, Done> {
    const NAME: &str = "files.geojson";
    let path = match &options.local_index {
        Some(path) => PathBuf::from(path),
        None => {
            let url = format!("{endpoint}/{NAME}");
            match context.download_file(&url, false, &mut |_| true) {
                Ok(path) => path,
                Err(_) => return fail(streams, &format!("Cannot download {NAME}")),
            }
        }
    };
    match std::fs::read(&path) {
        Ok(content) => Ok(content),
        Err(_) => fail(streams, &format!("Cannot open {}", path.display())),
    }
}

/// The features of the index.
fn parse(index: &[u8], streams: &mut Streams<'_>) -> Result<Vec<Value>, Done> {
    let mut json: Value = match serde_json::from_slice(index) {
        Ok(json) => json,
        Err(error) => {
            let message = error.to_string();
            let message = if message.starts_with("recursion limit exceeded") {
                "Too deep nesting in JSON content".to_owned()
            } else {
                message
            };
            return fail(streams, &format!("Error: {message}"));
        }
    };
    match json.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        // Upstream goes through the values of an object too.
        Some(Value::Object(features)) => Ok(features.into_iter().map(|(_, value)| value).collect()),
        Some(feature) => Ok(vec![feature]),
        None => fail(streams, "Error: no features member"),
    }
}

/// Downloads the files that are not there, or says which they are.
fn download(
    context: &Context,
    options: &Options,
    endpoint: &str,
    selected: &[Selected],
    streams: &mut Streams<'_>,
) -> Result<(), Done> {
    let mut total: u64 = 0;
    let mut wanted = Vec::new();
    for file in selected {
        let url = format!("{endpoint}/{}", file.name);
        match context.is_download_needed(&url, false) {
            Ok(true) => {
                total = total.wrapping_add(file.size);
                wanted.push(url);
            }
            // As upstream, a file that cannot be asked for counts as there.
            Ok(false) | Err(_) => {
                if !options.is_quiet {
                    writeln!(streams.output, "{url} already downloaded.")?;
                }
            }
        }
    }
    if !options.is_quiet && total > 0 {
        const MEGABYTE: u64 = 1024 * 1024;
        if total > MEGABYTE {
            writeln!(
                streams.output,
                "Total size to download: {} MB",
                total / MEGABYTE
            )?;
        } else {
            writeln!(streams.output, "Total to download: {total} bytes")?;
        }
    }
    for (number, url) in (1..).zip(&wanted) {
        if !options.is_quiet {
            let verb = if options.is_dry_run {
                "Would download"
            } else {
                "Downloading"
            };
            writeln!(
                streams.output,
                "{verb} {url}... ({number} / {})",
                wanted.len()
            )?;
            streams.output.flush()?;
        }
        if !options.is_dry_run && context.download_file(url, false, &mut |_| true).is_err() {
            return fail(streams, &format!("Cannot download {url}"));
        }
    }
    Ok(())
}
