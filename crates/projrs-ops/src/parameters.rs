// Upstream: PROJ/src/param.cpp

//! The parameters of one operation.

use std::sync::atomic::{AtomicBool, Ordering};

use projrs_core::sexagesimal::{leading_number, parse_angle};

use crate::OperationError;

/// One parameter, such as `lat_0=45` or `south`.
#[derive(Debug)]
struct Entry {
    key: String,
    /// Empty if the parameter has no `=`.
    value: String,
    /// Whether something asked for it.
    is_used: AtomicBool,
}

impl Clone for Entry {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            value: self.value.clone(),
            is_used: AtomicBool::new(self.is_used.load(Ordering::Relaxed)),
        }
    }
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.value == other.value
    }
}

impl Eq for Entry {}

/// The parameters of one operation, in order. The first one with a name counts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Parameters(Vec<Entry>);

impl Parameters {
    /// Reads parameters from words such as `lat_0=45`, with or without a `+` in
    /// front.
    pub fn from_words<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        let mut parameters = Self::default();
        for word in words {
            parameters.push(word);
        }
        parameters
    }

    /// Adds a parameter at the end.
    pub(crate) fn push(&mut self, word: &str) {
        let word = word.strip_prefix('+').unwrap_or(word);
        let (key, value) = word.split_once('=').unwrap_or((word, ""));
        self.0.push(Entry {
            key: key.to_owned(),
            value: value.to_owned(),
            is_used: AtomicBool::new(false),
        });
    }

    /// The text of a parameter. It is empty if the parameter has no value.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        let entry = self.0.iter().find(|entry| entry.key == key)?;
        entry.is_used.store(true, Ordering::Relaxed);
        Some(&entry.value)
    }

    /// The parameters as they were given, without a `+`, and whether something
    /// asked for them. Upstream: the `used` flags of `paralist`.
    pub(crate) fn usage(&self) -> Vec<(String, bool)> {
        let word = |entry: &Entry| {
            let word = if entry.value.is_empty() {
                entry.key.clone()
            } else {
                format!("{}={}", entry.key, entry.value)
            };
            (word, entry.is_used.load(Ordering::Relaxed))
        };
        self.0.iter().map(word).collect()
    }

    /// Whether a parameter is given.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.text(key).is_some()
    }

    /// Whether a parameter is given. Unlike [`Self::has`], this does not count
    /// as a use of it.
    pub(crate) fn is_given(&self, key: &str) -> bool {
        self.0.iter().any(|entry| entry.key == key)
    }

    /// The number of a parameter. A text without a number gives 0.
    #[must_use]
    pub fn number(&self, key: &str) -> Option<f64> {
        self.text(key).map(|text| leading_number(text).0)
    }

    /// The angle of a parameter in radians. A text without an angle gives 0.
    ///
    /// # Errors
    /// Returns an error if the degrees, minutes, and seconds have a wrong order,
    /// or if a number is too large.
    pub fn angle(&self, key: &'static str) -> Result<Option<f64>, OperationError> {
        let Some(text) = self.text(key) else {
            return Ok(None);
        };
        match parse_angle(text) {
            Some((angle, _)) => Ok(Some(angle)),
            None => Err(invalid_text(key, text)),
        }
    }

    /// The integer of a parameter. An empty text gives 0.
    ///
    /// # Errors
    /// Returns an error if the text has anything but digits.
    pub fn integer(&self, key: &'static str) -> Result<Option<i32>, OperationError> {
        let Some(text) = self.text(key) else {
            return Ok(None);
        };
        if text.is_empty() {
            return Ok(Some(0));
        }
        let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
        match text.parse() {
            Ok(value) if is_number => Ok(Some(value)),
            _ => Err(invalid_text(key, text)),
        }
    }

    /// All parameters as words, such as `lat_0=45`.
    pub(crate) fn words(&self) -> impl Iterator<Item = String> {
        self.0.iter().map(|Entry { key, value, .. }| {
            if value.is_empty() {
                key.clone()
            } else {
                format!("{key}={value}")
            }
        })
    }

    /// Whether a switch is on: given without a value, or with a value that
    /// starts with `t` or `T`.
    ///
    /// # Errors
    /// Returns an error if the value starts with anything but `t`, `T`, `f`, or
    /// `F`.
    pub fn flag(&self, key: &'static str) -> Result<bool, OperationError> {
        match self.text(key) {
            None => Ok(false),
            Some(text) => match text.bytes().next() {
                None | Some(b't' | b'T') => Ok(true),
                Some(b'f' | b'F') => Ok(false),
                Some(_) => Err(invalid_text(key, text)),
            },
        }
    }
}

/// The error for a text that cannot be read.
pub(crate) fn invalid_text(parameter: &'static str, text: &str) -> OperationError {
    OperationError::InvalidText {
        parameter,
        text: text.to_owned(),
    }
}

/// The error for a value outside its valid range.
pub(crate) const fn invalid_value(
    parameter: &'static str,
    value: f64,
    requirement: &'static str,
) -> OperationError {
    OperationError::InvalidParameter {
        parameter,
        value,
        requirement,
    }
}
