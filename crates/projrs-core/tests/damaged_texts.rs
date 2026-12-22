//! Random, damaged, and very long texts through every reader. A reader may
//! refuse a text, but it must not panic, overflow the stack, or take a time that
//! grows much faster than the length of the text.
//!
//! The environment variable `PROPTEST_CASES` sets the number of cases, see
//! `docs/design/phase1.md` section 8.

#![allow(clippy::panic)]

mod crs_generator;
#[path = "crs_round_trip/run.rs"]
mod run;

use std::time::{Duration, Instant};

use crs_generator::crs::any_crs;
use projrs_core::crs::Crs;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions, ProjJsonReader};
use projrs_core::user_input::UserInputReader;
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

/// Much more than any of these texts needs, also without optimization. A time
/// that grows with the square of the length exceeds it for the long texts.
const LIMIT: Duration = Duration::from_secs(10);

fn read_with_every_reader(text: &str) {
    let timed = |name: &str, read: &dyn Fn()| {
        let start = Instant::now();
        read();
        let time = start.elapsed();
        assert!(
            time < LIMIT,
            "{name} took {time:?} for {} bytes: {:.200}",
            text.len(),
            text
        );
    };
    timed("strict WKT", &|| drop(WktReader::new().read(text)));
    timed("WKT", &|| {
        drop(WktReader::new().with_strict(false).read(text));
    });
    timed("PROJJSON", &|| drop(ProjJsonReader::new().read(text)));
    timed("PROJ string", &|| drop(ProjStringReader::new().read(text)));
    timed("user input", &|| drop(UserInputReader::new().read(text)));
}

/// Pieces that mean something to a reader.
const PIECES: [&str; 48] = [
    "[",
    "]",
    "(",
    ")",
    "{",
    "}",
    ",",
    ":",
    "\"",
    "\"\"",
    " ",
    "\n",
    "+",
    "=",
    "@",
    "-",
    ".",
    "0",
    "1",
    "9999999999999999999",
    "1e999",
    "nan",
    "é",
    "“",
    "\u{0}",
    "\\",
    "\\u",
    "null",
    "true",
    "ID",
    "AXIS",
    "CS",
    "UNIT",
    "USAGE",
    "BOUNDCRS",
    "COMPD_CS",
    "EXTENSION",
    "\"type\"",
    "\"name\"",
    "urn:ogc:def:crs:",
    "EPSG:",
    "+proj=",
    "+step ",
    "+init=",
    "+type=crs",
    "+towgs84=",
    "+axis=",
    "+units=",
];

/// The CRS in one of the forms that the writers have.
fn text_of(crs: &Crs, form: usize) -> Option<String> {
    let wkt = |version| crs.to_wkt(&WktOptions::new(version)).ok();
    let proj = |convention| {
        let options = ProjStringOptions::new().with_convention(convention);
        crs.to_proj_string(&options).ok()
    };
    match form {
        0 => wkt(WktVersion::Wkt2_2019),
        1 => wkt(WktVersion::Wkt2_2015),
        2 => wkt(WktVersion::Wkt1Gdal),
        3 => wkt(WktVersion::Wkt1Esri),
        4 => Some(crs.to_projjson(&ProjJsonOptions::new())),
        5 => proj(ProjConvention::Proj4),
        _ => proj(ProjConvention::Proj5),
    }
}

#[derive(Clone, Debug)]
enum Damage {
    Remove(Index, usize),
    Repeat(Index, usize, usize),
    Insert(Index, &'static str),
    Cut(Index),
    Move(Index, usize, Index),
}

fn damage() -> impl Strategy<Value = Damage> {
    let piece = prop::sample::select(&PIECES[..]);
    prop_oneof![
        3 => (any::<Index>(), 1..40_usize).prop_map(|(at, n)| Damage::Remove(at, n)),
        1 => (any::<Index>(), 1..200_usize, 1..50_usize)
            .prop_map(|(at, n, times)| Damage::Repeat(at, n, times)),
        4 => (any::<Index>(), piece).prop_map(|(at, piece)| Damage::Insert(at, piece)),
        1 => any::<Index>().prop_map(Damage::Cut),
        1 => (any::<Index>(), 1..100_usize, any::<Index>())
            .prop_map(|(from, n, to)| Damage::Move(from, n, to)),
    ]
}

fn apply(text: &str, damages: &[Damage]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for damage in damages {
        let length = chars.len();
        let at = |index: &Index| index.index(length + 1);
        let range = |index: &Index, n: usize| at(index)..(at(index) + n).min(length);
        match damage {
            Damage::Remove(start, n) => drop(chars.drain(range(start, *n))),
            Damage::Repeat(start, n, times) => {
                let range = range(start, *n);
                let part: Vec<char> = chars[range.clone()].to_vec();
                chars.splice(range.end..range.end, part.repeat(*times));
            }
            Damage::Insert(start, piece) => {
                let start = at(start);
                chars.splice(start..start, piece.chars());
            }
            Damage::Cut(start) => chars.truncate(at(start)),
            Damage::Move(from, n, to) => {
                let part: Vec<char> = chars.drain(range(from, *n)).collect();
                let to = to.index(chars.len() + 1);
                chars.splice(to..to, part);
            }
        }
    }
    chars.into_iter().collect()
}

#[test]
fn damaged_texts() {
    let strategy = (any_crs(), 0..7_usize, vec(damage(), 0..6));
    run::check(strategy, |(crs, form, damages)| {
        if let Some(text) = text_of(&crs, form) {
            read_with_every_reader(&apply(&text, &damages));
        }
        Ok(())
    });
}

#[test]
fn random_texts() {
    let pieces = vec(prop::sample::select(&PIECES[..]), 0..200).prop_map(|p| p.concat());
    let start = prop::sample::select(vec![
        "",
        "GEOGCRS[",
        "PROJCS[\"a\",",
        "{\"type\":",
        "+proj=",
        "urn:ogc:def:",
        "EPSG:",
    ]);
    let strategy = (start, prop_oneof![pieces, any::<String>()]);
    run::check(strategy, |(start, rest)| {
        read_with_every_reader(&format!("{start}{rest}"));
        Ok(())
    });
}

/// Deep nesting and long lists, such as a stack or a quadratic step would fail.
#[test]
fn long_texts() {
    const N: usize = 20_000;
    let geographic = |more: &str| {
        format!(
            "GEOGCRS[\"a\",DATUM[\"d\",ELLIPSOID[\"e\",1,0]],CS[ellipsoidal,2],\
             AXIS[\"latitude\",north],AXIS[\"longitude\",east],\
             ANGLEUNIT[\"degree\",0.0174532925199433]{more}]"
        )
    };
    let mut texts: Vec<String> = [
        "A[",
        "GEOGCRS[",
        "COMPD_CS[\"a\",",
        "BOUNDCRS[SOURCECRS[",
        "[",
        "{\"a\":",
        "{\"type\":\"CompoundCRS\",\"components\":[",
        "+step +proj=longlat ",
        "urn:ogc:def:crs,",
        "4326+",
        "@",
        "\"",
    ]
    .iter()
    .flat_map(|part| {
        let long = part.repeat(N);
        ["", "+proj=pipeline ", "EPSG:", "+proj=longlat +title="]
            .map(|start| format!("{start}{long}"))
    })
    .collect();
    texts.extend([
        geographic(&",ID[\"A\",1]".repeat(N)),
        geographic(&",USAGE[SCOPE[\"s\"],AREA[\"a\"]]".repeat(N)),
        geographic(&",REMARK[\"r\"]".repeat(N)),
        format!(
            "GEOGCRS[\"a\",ENSEMBLE[\"d\"{},ELLIPSOID[\"e\",1,0],ENSEMBLEACCURACY[1]]]",
            ",MEMBER[\"m\"]".repeat(N)
        ),
        format!("+proj=longlat {}+type=crs", "+a=1 ".repeat(N)),
        format!(
            "+proj=longlat {}+type=crs",
            (0..N).map(|i| format!("+k{i}=1 ")).collect::<String>()
        ),
        format!("+proj=longlat +ellps=WGS84 +towgs84={}", "1,".repeat(N)),
    ]);
    for text in &texts {
        read_with_every_reader(text);
    }
}
