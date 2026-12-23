// Upstream: PROJ/src/iso19111/io.cpp

//! The PROJ string formatter: steps are added to it, and [`finish`] returns
//! the text with all simplifications applied.
//!
//! [`ProjStringWriter::finish`]: ProjStringWriter::finish

use super::{ProjConvention, ProjStringOptions};
use crate::number_format::format_number_with;
use crate::proj_string::{Parameter, ProjString};

/// One step of the text being built.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WriterStep {
    /// The operation name from `+proj=` or `+init=`.
    pub(super) name: String,
    /// Whether the name came from `+init=`.
    pub(super) is_init: bool,
    /// Whether the step is inverted.
    pub(super) is_inverted: bool,
    /// The parameters, in order. Flags have an empty value.
    pub(super) params: Vec<(String, String)>,
}

impl WriterStep {
    /// Returns whether the parameter is present with exactly this value.
    pub(super) fn has(&self, key: &str, value: &str) -> bool {
        self.params
            .iter()
            .any(|(other_key, other_value)| other_key == key && other_value == value)
    }

    /// Returns whether the parameter is present.
    pub(super) fn has_key(&self, key: &str) -> bool {
        self.params.iter().any(|(other_key, _)| other_key == key)
    }
}

/// Where an inversion started.
struct InversionMark {
    /// The last step before the inversion, if there was one.
    start: Option<usize>,
    /// Whether steps added inside are inverted.
    state: bool,
}

/// Builds a PROJ string from steps.
///
/// A writer is used once: export code adds steps and parameters to it, and
/// [`finish`](Self::finish) returns the text.
pub struct ProjStringWriter {
    convention: ProjConvention,
    approx_tmerc: bool,
    multi_line: bool,
    indentation: usize,
    line_length: usize,
    pub(super) steps: Vec<WriterStep>,
    global: Vec<(String, String)>,
    inversion: Vec<InversionMark>,
    omit_longlat: bool,
    omit_z_unit: Vec<bool>,
    omit_horizontal: Vec<bool>,
    add_no_defs: bool,
    crs_export: bool,
    legacy_context: bool,
    normalize: bool,
    coord_operation_optimizations: bool,
    towgs84: Vec<f64>,
    vertical_grids: String,
    geoid_crs: String,
    horizontal_grids: String,
    base_geographic: Option<String>,
}

impl ProjStringWriter {
    /// Creates a writer with the given options.
    #[must_use]
    pub fn new(options: &ProjStringOptions) -> Self {
        Self {
            convention: options.convention,
            approx_tmerc: options.approx_tmerc,
            multi_line: options.multi_line,
            indentation: options.indentation,
            line_length: options.line_length,
            steps: Vec::new(),
            global: Vec::new(),
            inversion: vec![InversionMark {
                start: None,
                state: false,
            }],
            omit_longlat: false,
            omit_z_unit: vec![false],
            omit_horizontal: vec![false],
            add_no_defs: true,
            crs_export: false,
            legacy_context: false,
            normalize: false,
            coord_operation_optimizations: false,
            towgs84: Vec::new(),
            vertical_grids: String::new(),
            geoid_crs: String::new(),
            horizontal_grids: String::new(),
            base_geographic: None,
        }
    }

    /// The PROJ string form that is written.
    #[must_use]
    pub(crate) const fn convention(&self) -> ProjConvention {
        self.convention
    }

    /// Returns whether transverse Mercator uses the approximate form.
    #[must_use]
    pub(crate) const fn approx_tmerc(&self) -> bool {
        self.approx_tmerc
    }

    /// Returns whether the object being written is a CRS.
    #[must_use]
    pub(crate) const fn is_crs_export(&self) -> bool {
        self.crs_export
    }

    /// Sets whether the object being written is a CRS.
    pub(crate) fn set_crs_export(&mut self, crs_export: bool) {
        self.crs_export = crs_export;
    }

    /// Returns whether `+no_defs` is added to a CRS.
    #[must_use]
    pub const fn add_no_defs(&self) -> bool {
        self.add_no_defs
    }

    /// Sets whether `+no_defs` is added to a CRS.
    pub fn set_add_no_defs(&mut self, add_no_defs: bool) {
        self.add_no_defs = add_no_defs;
    }

    /// Returns whether the text omits `+proj=longlat` where possible.
    #[must_use]
    pub(crate) const fn omit_longlat(&self) -> bool {
        self.omit_longlat
    }

    /// Sets whether the text omits `+proj=longlat` where possible.
    pub(crate) fn set_omit_longlat(&mut self, omit: bool) {
        self.omit_longlat = omit;
    }

    /// Returns whether height unit conversions are left out.
    #[must_use]
    pub(crate) fn omit_z_unit(&self) -> bool {
        self.omit_z_unit.last().copied().unwrap_or(false)
    }

    /// Leaves height unit conversions out until the matching pop.
    pub fn push_omit_z_unit(&mut self) {
        self.omit_z_unit.push(true);
    }

    /// Undoes [`push_omit_z_unit`](Self::push_omit_z_unit).
    pub fn pop_omit_z_unit(&mut self) {
        if self.omit_z_unit.len() > 1 {
            self.omit_z_unit.pop();
        }
    }

    /// Returns whether horizontal conversions are left out of a vertical one.
    #[must_use]
    pub fn omit_horizontal(&self) -> bool {
        self.omit_horizontal.last().copied().unwrap_or(false)
    }

    /// Leaves horizontal conversions out until the matching pop.
    pub fn push_omit_horizontal(&mut self) {
        self.omit_horizontal.push(true);
    }

    /// Undoes [`push_omit_horizontal`](Self::push_omit_horizontal).
    pub fn pop_omit_horizontal(&mut self) {
        if self.omit_horizontal.len() > 1 {
            self.omit_horizontal.pop();
        }
    }

    /// Returns whether old names for datums are used.
    #[must_use]
    pub(crate) const fn legacy_context(&self) -> bool {
        self.legacy_context
    }

    /// Sets whether the PROJ strings of CRSs become steps of an operation, as
    /// for the first versions of `proj_create_crs_to_crs`. Datums then have old
    /// names, and the caller adds the units and axis order of geographic CRSs.
    pub fn set_legacy_context(&mut self, legacy_context: bool) {
        self.legacy_context = legacy_context;
        self.crs_export = legacy_context;
    }

    /// Sorts the parameters of each step when the text is finished.
    pub fn set_normalize_output(&mut self) {
        self.normalize = true;
    }

    /// Lets later simplifications merge steps of a coordinate operation.
    #[doc(hidden)]
    pub fn set_coord_operation_optimizations(&mut self, enable: bool) {
        self.coord_operation_optimizations = enable;
    }

    /// The `TOWGS84` parameters of a bound CRS.
    #[must_use]
    pub(crate) fn towgs84(&self) -> &[f64] {
        &self.towgs84
    }

    /// Sets the `TOWGS84` parameters of a bound CRS.
    pub(crate) fn set_towgs84(&mut self, params: &[f64]) {
        params.clone_into(&mut self.towgs84);
    }

    /// The grids with the height of the geoid.
    #[must_use]
    pub(crate) fn vertical_grids(&self) -> &str {
        &self.vertical_grids
    }

    /// The CRS that the grids above refer to.
    #[must_use]
    pub(crate) fn geoid_crs(&self) -> &str {
        &self.geoid_crs
    }

    /// Sets the grids with the height of the geoid.
    pub(crate) fn set_vertical_grids(&mut self, grids: &str, geoid_crs: &str) {
        grids.clone_into(&mut self.vertical_grids);
        geoid_crs.clone_into(&mut self.geoid_crs);
    }

    /// The grids with the datum shift.
    #[must_use]
    pub(crate) fn horizontal_grids(&self) -> &str {
        &self.horizontal_grids
    }

    /// Sets the grids with the datum shift.
    pub(crate) fn set_horizontal_grids(&mut self, grids: &str) {
        grids.clone_into(&mut self.horizontal_grids);
    }

    /// The name of the horizontal part of a compound CRS, if there is one.
    #[must_use]
    pub(crate) fn base_geographic(&self) -> Option<&str> {
        self.base_geographic.as_deref()
    }

    /// Sets the name of the horizontal part of a compound CRS.
    pub(crate) fn set_base_geographic(&mut self, name: Option<&str>) {
        self.base_geographic = name.map(str::to_owned);
    }

    /// The number of steps so far. Calling [`finish`](Self::finish) changes it.
    #[must_use]
    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    /// Starts a step with an operation name.
    pub fn add_step(&mut self, name: &str) {
        self.steps.push(WriterStep {
            name: name.to_owned(),
            ..WriterStep::default()
        });
    }

    /// Marks the last step as inverted or not.
    pub fn set_current_step_inverted(&mut self, inverted: bool) {
        if let Some(step) = self.steps.last_mut() {
            step.is_inverted = inverted;
        }
    }

    /// Inverts the steps added until [`stop_inversion`](Self::stop_inversion).
    pub fn start_inversion(&mut self) {
        let start = self.steps.len().checked_sub(1);
        let state = !self.inversion.last().is_some_and(|mark| mark.state);
        self.inversion.push(InversionMark { start, state });
    }

    /// Inverts the steps added since [`start_inversion`](Self::start_inversion).
    pub fn stop_inversion(&mut self) {
        let Some(mark) = self.inversion.pop() else {
            return;
        };
        let start = mark.start.map_or(0, |start| start + 1);
        for step in &mut self.steps[start..] {
            step.is_inverted = !step.is_inverted;
            for (key, _) in &mut step.params {
                if key == "omit_fwd" {
                    *key = "omit_inv".to_owned();
                } else if key == "omit_inv" {
                    *key = "omit_fwd".to_owned();
                }
            }
        }
        self.steps[start..].reverse();
    }

    /// Returns whether added steps are currently inverted.
    #[must_use]
    pub fn is_inverted(&self) -> bool {
        self.inversion.last().is_some_and(|mark| mark.state)
    }

    /// Returns whether the last step has the parameter.
    #[must_use]
    pub fn has_param(&self, name: &str) -> bool {
        self.steps.last().is_some_and(|step| step.has_key(name))
    }

    /// Adds a flag such as `+over` to the last step.
    pub fn add_flag(&mut self, name: &str) {
        self.push_param(name, String::new());
    }

    /// Adds an integer parameter to the last step.
    pub fn add_int(&mut self, name: &str, value: i32) {
        self.push_param(name, value.to_string());
    }

    /// Adds a number parameter to the last step.
    pub fn add_number(&mut self, name: &str, value: f64) {
        self.push_param(name, format_param(name, value));
    }

    /// Adds a parameter with several comma-separated numbers.
    pub fn add_numbers(&mut self, name: &str, values: &[f64]) {
        let text = values
            .iter()
            .map(|value| format_param(name, *value))
            .collect::<Vec<_>>()
            .join(",");
        self.push_param(name, text);
    }

    /// Adds a text parameter to the last step.
    pub fn add_value(&mut self, name: &str, value: &str) {
        self.push_param(name, value.to_owned());
    }

    /// Adds the steps and global parameters of a parsed PROJ string.
    pub fn ingest(&mut self, string: &ProjString) {
        for step in &string.steps {
            self.steps.push(WriterStep {
                name: step.name.clone(),
                is_init: step.is_init,
                is_inverted: step.is_inverted,
                params: step.parameters.iter().map(ingested_param).collect(),
            });
        }
        self.global
            .extend(string.global_parameters.iter().map(ingested_param));
    }

    /// The steps as they were added, before they are shortened.
    pub(crate) fn raw_steps(&self) -> &[WriterStep] {
        &self.steps
    }

    /// Adds steps that another writer has collected.
    pub(crate) fn add_raw_steps(&mut self, steps: &[WriterStep]) {
        self.steps.extend_from_slice(steps);
    }

    /// The names of the grids that the steps read.
    #[must_use]
    pub fn used_grid_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for step in &self.steps {
            for (key, value) in &step.params {
                if key == "grids" || key == "file" {
                    names.extend(value.split(',').map(str::to_owned));
                }
            }
        }
        names.sort();
        names.dedup();
        names
    }

    /// Returns the text with all simplifications applied.
    #[must_use]
    pub fn finish(mut self) -> String {
        let options = super::simplify::SimplifyOptions {
            normalize: self.normalize,
            coord_operation_optimizations: self.coord_operation_optimizations,
        };
        super::simplify::simplify(&mut self.steps, &options);
        render(
            &self.steps,
            &self.global,
            self.multi_line,
            self.indentation,
            self.line_length,
        )
    }

    fn push_param(&mut self, name: &str, value: String) {
        if self.steps.is_empty() {
            self.add_step("");
        }
        if let Some(step) = self.steps.last_mut() {
            step.params.push((name.to_owned(), value));
        }
    }
}

fn ingested_param(param: &Parameter) -> (String, String) {
    (param.key.clone(), param.value.clone().unwrap_or_default())
}

/// Writes a number parameter, rounding away noise after one decimal.
fn format_param(name: &str, value: f64) -> String {
    if name == "dt" {
        return format_number_with(value, 7);
    }
    crate::proj_string::format_parameter(value)
}

/// Quotes a value with a space in it, doubling inner quotes.
fn quote(value: &str) -> String {
    if !value.contains(' ') {
        return value.to_owned();
    }
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for character in value.chars() {
        if character == '"' {
            quoted.push('"');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

/// Writes the steps as one line, or one step per line.
fn render(
    steps: &[WriterStep],
    global: &[(String, String)],
    multi_line: bool,
    indentation: usize,
    line_length: usize,
) -> String {
    let mut text = String::new();
    let needs_pipeline = steps.len() > 1
        || steps.first().is_some_and(|step| {
            step.is_inverted || step.has_key("omit_inv") || step.has_key("omit_fwd")
        })
        || !global.is_empty();
    let mut indent = 0;
    if needs_pipeline {
        push_part(&mut text, "+proj=pipeline");
        for (key, value) in global {
            push_part(&mut text, "+");
            text.push_str(key);
            if !value.is_empty() {
                text.push('=');
                text.push_str(&quote(value));
            }
        }
        if multi_line {
            indent += 1;
        }
    }

    for step in steps {
        let mut line = String::new();
        if !text.is_empty() {
            if multi_line {
                line.push_str(&" ".repeat(indent * indentation));
                line.push_str("+step");
            } else {
                line.push_str(" +step");
            }
        }
        if step.is_inverted {
            line.push_str(" +inv");
        }
        if !step.name.is_empty() {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(if step.is_init { "+init=" } else { "+proj=" });
            line.push_str(&step.name);
        }
        for (key, value) in &step.params {
            let mut part = String::from("+");
            part.push_str(key);
            if !value.is_empty() {
                part.push('=');
                part.push_str(&quote(value));
            }
            if line_length > 0 && multi_line && line.len() + part.len() > line_length {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&line);
                line = " ".repeat(indent * indentation + "+step ".len());
            } else if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&part);
        }
        if multi_line && !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&line);
    }

    if text.is_empty() {
        push_part(&mut text, "+proj=noop");
    }
    text
}

/// Adds a part after a space, unless the text is empty.
fn push_part(text: &mut String, part: &str) {
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(part);
}
