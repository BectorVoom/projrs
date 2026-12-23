// Upstream: PROJ/src/apps/projsync.cpp

//! The command line.

use super::{Done, fail, warn};
use crate::Streams;

/// Where the files go.
pub(super) enum Folder {
    UserWritable,
    System,
    Given(String),
}

/// The values of `--bbox`, with `east` above `west` across the date line.
#[derive(Clone, Copy)]
pub(super) struct Bbox {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

#[allow(clippy::struct_excessive_bools)] // One flag for each option.
pub(super) struct Options {
    pub folder: Folder,
    pub endpoint: Option<String>,
    pub local_index: Option<String>,
    pub lists_files: bool,
    pub source_id: String,
    pub area_of_use: String,
    pub file: String,
    pub bbox: Option<Bbox>,
    /// Whether a file only has to touch the area of `--bbox`.
    pub intersects: bool,
    pub is_dry_run: bool,
    pub is_quiet: bool,
    pub is_verbose: bool,
    pub includes_world: bool,
    pub takes_all: bool,
    pub filters_versions: bool,
}

const USAGE: &str = "usage: projsync 
          [--endpoint URL]
          [--local-geojson-file FILENAME]
          ([--user-writable-directory] | [--system-directory] | [--target-dir DIRNAME])
          [--bbox west_long,south_lat,east_long,north_lat]
          [--spatial-test contains|intersects]
          [--source-id ID] [--area-of-use NAME]
          [--file NAME]
          [--all] [--exclude-world-coverage]
          [--quiet | --verbose] [--dry-run] [--list-files]
          [--no-version-filtering]";

fn usage<T>(streams: &mut Streams<'_>) -> Result<T, Done> {
    fail(streams, USAGE)
}

fn bbox(text: &str, streams: &mut Streams<'_>) -> Result<Bbox, Done> {
    let words: Vec<&str> = text.split(',').collect();
    let [west, south, east, north] = words[..] else {
        warn(
            streams,
            &format!("Incorrect number of values for option --bbox: {text}"),
        )?;
        return usage(streams);
    };
    let number = |word: &str| word.trim_start().parse::<f64>().ok();
    let (Some(mut west), Some(south), Some(mut east), Some(north)) =
        (number(west), number(south), number(east), number(north))
    else {
        warn(
            streams,
            &format!("Invalid value for option --bbox: {text}, non double value"),
        )?;
        return usage(streams);
    };
    if west > 180.0 && east > west {
        west -= 360.0;
        east -= 360.0;
    } else if west < -180.0 && east > west {
        west += 360.0;
        east += 360.0;
    } else if west.abs() < 180.0 && east.abs() < 180.0 && east < west {
        east += 360.0;
    }
    Ok(Bbox {
        west,
        south,
        east,
        north,
    })
}

pub(super) fn parse(arguments: &[String], streams: &mut Streams<'_>) -> Result<Options, Done> {
    let mut options = Options {
        folder: Folder::UserWritable,
        endpoint: None,
        local_index: None,
        lists_files: false,
        source_id: String::new(),
        area_of_use: String::new(),
        file: String::new(),
        bbox: None,
        intersects: true,
        is_dry_run: false,
        is_quiet: false,
        is_verbose: false,
        includes_world: true,
        takes_all: false,
        filters_versions: true,
    };
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let argument = argument.as_str();
        // An option that needs a value and has none is an unknown option.
        let takes_value = matches!(
            argument,
            "--endpoint"
                | "--target-dir"
                | "--local-geojson-file"
                | "--source-id"
                | "--area-of-use"
                | "--file"
                | "--bbox"
                | "--spatial-test"
        );
        if takes_value {
            let Some(value) = rest.next() else {
                return usage(streams);
            };
            match argument {
                "--endpoint" => options.endpoint = Some(value.clone()),
                "--target-dir" if value.is_empty() => options.folder = Folder::UserWritable,
                "--target-dir" => options.folder = Folder::Given(value.clone()),
                "--local-geojson-file" => {
                    options.local_index = Some(value.clone()).filter(|path| !path.is_empty());
                }
                "--source-id" => options.source_id.clone_from(value),
                "--area-of-use" => options.area_of_use.clone_from(value),
                "--file" => options.file.clone_from(value),
                "--bbox" => options.bbox = Some(bbox(value, streams)?),
                _ => {
                    options.intersects = match value.to_ascii_lowercase().as_str() {
                        "contains" => false,
                        "intersects" => true,
                        _ => {
                            warn(
                                streams,
                                &format!("Unrecognized value for option --spatial-test: {value}"),
                            )?;
                            return usage(streams);
                        }
                    };
                }
            }
            continue;
        }
        match argument {
            "--user-writable-directory" => {}
            "--system-directory" => options.folder = Folder::System,
            "--list-files" => options.lists_files = true,
            "--dry-run" => options.is_dry_run = true,
            "--exclude-world-coverage" => options.includes_world = false,
            "--all" => options.takes_all = true,
            "--no-version-filtering" => options.filters_versions = false,
            "-q" | "--quiet" => options.is_quiet = true,
            "--verbose" => options.is_verbose = true,
            _ => return usage(streams),
        }
    }
    let asks_for_files = options.lists_files
        || options.takes_all
        || options.bbox.is_some()
        || !(options.file.is_empty()
            && options.source_id.is_empty()
            && options.area_of_use.is_empty());
    if !asks_for_files {
        warn(
            streams,
            "At least one of --list-files, --file, --source-id, --area-of-use, --bbox or --all \
             must be specified.\n",
        )?;
        return usage(streams);
    }
    Ok(options)
}
