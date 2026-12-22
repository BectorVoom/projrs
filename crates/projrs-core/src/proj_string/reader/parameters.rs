// Upstream: PROJ/src/iso19111/io.cpp

//! The parameters of a PROJ string, and which of them were read.

use crate::catalog::{Catalog, CatalogError};
use crate::number_format::format_number;
use std::cell::Cell;

use crate::RAD_TO_DEG;
use crate::number_format::parse_number;
use crate::parse_error::{ParseError, ParseErrorKind};
use crate::proj_string::{Parameter, ProjString};
use crate::sexagesimal::parse_angle;

/// One parameter.
#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    /// Empty if there is no value.
    pub value: String,
    is_read: Cell<bool>,
}

impl Entry {
    pub fn new(key: &str, value: &str) -> Self {
        Self {
            key: key.to_owned(),
            value: value.to_owned(),
            is_read: Cell::new(false),
        }
    }
}

impl From<&Parameter> for Entry {
    fn from(parameter: &Parameter) -> Self {
        Self::new(
            &parameter.key,
            parameter.value.as_deref().unwrap_or_default(),
        )
    }
}

/// One step with its parameters.
#[derive(Clone, Debug, Default)]
pub struct StepEntries {
    pub name: String,
    pub is_inverted: bool,
    pub entries: Vec<Entry>,
}

/// A whole PROJ string. Names of parameters ignore case here, as in upstream.
#[derive(Debug)]
pub struct Parameters {
    pub title: String,
    pub globals: Vec<Entry>,
    pub steps: Vec<StepEntries>,
    /// The text that goes into the CRS if it has parameters without meaning.
    pub text: String,
    /// Whether `nadgrids=@null` only marks a web Mercator.
    pub ignores_nadgrids: Cell<bool>,
}

impl Parameters {
    /// Lets the catalog correct each `+towgs84` with seven numbers.
    pub fn correct_towgs84(&mut self, catalog: &dyn Catalog) -> Result<(), CatalogError> {
        let steps = self.steps.iter_mut().map(|step| &mut step.entries);
        for entries in steps.chain(std::iter::once(&mut self.globals)) {
            let found = entries
                .iter_mut()
                .find(|entry| entry.key.eq_ignore_ascii_case("towgs84"));
            let Some(entry) = found else {
                continue;
            };
            let numbers: Result<Vec<f64>, _> = entry.value.split(',').map(str::parse).collect();
            let Some(mut values) = numbers.ok().and_then(|found| found.try_into().ok()) else {
                continue;
            };
            let old: [f64; 7] = values;
            catalog.correct_towgs84(&mut values)?;
            #[allow(clippy::float_cmp)] // Unchanged values are bit for bit the same.
            if values != old {
                entry.value = values.map(format_number).join(",");
            }
        }
        Ok(())
    }

    pub fn new(parsed: &ProjString, text: &str) -> Self {
        let entries = |parameters: &[Parameter]| parameters.iter().map(Entry::from).collect();
        Self {
            title: parsed.title.clone(),
            globals: entries(&parsed.global_parameters),
            steps: parsed
                .steps
                .iter()
                .map(|step| StepEntries {
                    name: step.name.clone(),
                    is_inverted: step.is_inverted,
                    entries: entries(&step.parameters),
                })
                .collect(),
            text: text.to_owned(),
            ignores_nadgrids: Cell::new(false),
        }
    }

    /// The name of the operation of a step.
    pub fn name(&self, step: usize) -> &str {
        self.steps.get(step).map_or("", |step| &step.name)
    }

    pub fn is_inverted(&self, step: usize) -> bool {
        self.steps.get(step).is_some_and(|step| step.is_inverted)
    }

    fn step_entries(&self, step: usize) -> &[Entry] {
        self.steps.get(step).map_or(&[], |step| &step.entries)
    }

    fn find(&self, step: usize, key: &str) -> Option<&str> {
        let entry = self
            .globals
            .iter()
            .chain(self.step_entries(step))
            .find(|entry| entry.key.eq_ignore_ascii_case(key))?;
        entry.is_read.set(true);
        Some(&entry.value)
    }

    /// The value of a global parameter, or empty.
    pub fn global(&self, key: &str) -> &str {
        let entry = self
            .globals
            .iter()
            .find(|entry| entry.key.eq_ignore_ascii_case(key));
        entry.map_or("", |entry| {
            entry.is_read.set(true);
            &entry.value
        })
    }

    /// Whether a parameter exists, also without a value.
    pub fn has(&self, step: usize, key: &str) -> bool {
        self.find(step, key).is_some()
    }

    /// The value of a parameter, or empty.
    pub fn get(&self, step: usize, key: &str) -> &str {
        self.find(step, key).unwrap_or_default()
    }

    /// The value of `k` or `k_0`, whichever comes first, or empty.
    pub fn scale(&self, step: usize) -> &str {
        let entry = self.step_entries(step).iter().find(|entry| {
            entry.key.eq_ignore_ascii_case("k") || entry.key.eq_ignore_ascii_case("k_0")
        });
        entry.map_or("", |entry| {
            entry.is_read.set(true);
            &entry.value
        })
    }

    /// Whether the only step has a parameter that nothing has read.
    pub fn has_unread(&self, step: usize) -> bool {
        self.steps.len() == 1
            && self
                .step_entries(step)
                .iter()
                .any(|entry| entry.key != "no_defs" && !entry.is_read.get())
    }

    /// The parameters of a step without a fixed meaning.
    pub fn entries(&self, step: usize) -> impl Iterator<Item = (&str, &str)> {
        self.step_entries(step)
            .iter()
            .map(|entry| (entry.key.as_str(), entry.value.as_str()))
    }
}

pub fn error(kind: ParseErrorKind) -> ParseError {
    ParseError::proj_string(0, kind)
}

/// The error for a parameter with a wrong value.
pub fn invalid(key: &'static str) -> ParseError {
    error(ParseErrorKind::InvalidParameter { key })
}

/// Reads the value of `key` as a number.
pub fn number(text: &str, key: &'static str) -> Result<f64, ParseError> {
    parse_number(text).ok_or_else(|| invalid(key))
}

/// Reads a number. A wrong text counts as 0.
pub fn number_or_zero(text: &str) -> f64 {
    parse_number(text).unwrap_or(0.0)
}

/// Reads an angle in degrees.
pub fn angle(text: &str) -> Option<f64> {
    parse_angle(text)
        .filter(|(_, length)| *length == text.len())
        .map(|(radians, _)| to_degrees(radians))
}

/// Reads an angle in degrees. A wrong text counts as 0.
pub fn angle_or_zero(text: &str) -> f64 {
    angle(text).unwrap_or(0.0)
}

pub const fn to_degrees(radians: f64) -> f64 {
    radians * RAD_TO_DEG
}
