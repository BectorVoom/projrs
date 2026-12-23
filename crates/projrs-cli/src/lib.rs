//! The command-line programs of PROJ. Each module is one program; the files in
//! `src/bin` only call [`run`] with it.
//!
//! The programs take the same options and print the same texts as upstream's.

#![deny(unsafe_code)]

pub mod cct;
pub mod cs2cs;
mod definitions;
pub mod geod;
pub mod gie;
mod input;
mod list_tables;
mod listings;
mod messages;
mod number_output;
pub mod numbers;
pub mod options;
pub mod proj;
pub mod projinfo;
#[cfg(feature = "network")]
pub mod projsync;

use std::io::{BufRead, Write};
use std::process::ExitCode;

/// What a program reads and writes.
pub struct Streams<'a> {
    /// Standard input.
    pub input: &'a mut dyn BufRead,
    /// Standard output.
    pub output: &'a mut dyn Write,
    /// Standard error.
    pub errors: &'a mut dyn Write,
}

/// A program. It gets its own name and the arguments after it, and returns the exit
/// code.
///
/// An error of a stream, such as a closed pipe, ends the program.
pub type Program = fn(&str, &[String], &mut Streams<'_>) -> std::io::Result<u8>;

/// The version of upstream that this port follows, as its programs print it.
const RELEASE: &str = "Rel. 9.10.0, March 1st, 2027";

/// Runs a program with the arguments and streams of this process.
pub fn run(program: Program) -> ExitCode {
    let mut arguments = std::env::args_os().map(|argument| argument.to_string_lossy().into_owned());
    let path = arguments.next().unwrap_or_default();
    let name = std::path::Path::new(&path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let arguments: Vec<String> = arguments.collect();
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    let result = program(
        &name,
        &arguments,
        &mut Streams {
            input: &mut std::io::stdin().lock(),
            output: &mut output,
            errors: &mut std::io::stderr().lock(),
        },
    );
    match result.and_then(|code| output.flush().map(|()| code)) {
        Ok(code) => ExitCode::from(code),
        Err(_) => ExitCode::FAILURE,
    }
}
