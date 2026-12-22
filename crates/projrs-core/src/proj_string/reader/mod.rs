// Upstream: PROJ/src/iso19111/io.cpp

//! Reads a PROJ string as a CRS.

mod axes;
mod datum;
mod geodetic;
mod init;
mod operations;
mod parameters;
mod projected;
mod setup;
mod units;

pub use init::init_file_words;

use std::fmt;

use crate::catalog::Catalog;
use crate::conversion::MethodMapping;
use crate::crs::Crs;
use crate::parse_error::{Outcome, ParseError, ParseErrorKind};
use crate::proj_string::ProjString;
use crate::proj_string::steps::double_quote_string_param_if_needed;
use crate::settings::Settings;

use self::geodetic::{
    geocentric_crs, geodetic_crs, height_crs, is_geocentric, is_geographic, with_transformations,
};
use self::parameters::{Entry, Parameters, StepEntries, error, invalid};
use self::projected::Projection;
use self::setup::set_up;

/// Reads a PROJ string as a CRS.
///
/// This needs `+type=crs`, as in upstream, except with `+init=`. Strings that
/// name an operation between CRSs are not supported.
///
/// `+init=epsg:...` and `+init=IGNF:...` need the PROJ4 init rules (see
/// [`Self::with_settings`]) and either a catalog or an init file with the name
/// `epsg` or `IGNF` in the search paths.
#[derive(Clone, Copy, Default)]
pub struct ProjStringReader<'a> {
    catalog: Option<&'a dyn Catalog>,
    settings: Option<&'a Settings>,
}

impl fmt::Debug for ProjStringReader<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProjStringReader")
            .field("has_catalog", &self.catalog.is_some())
            .field("settings", &self.settings)
            .finish()
    }
}

impl<'a> ProjStringReader<'a> {
    /// Creates a reader without a catalog and without settings.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            catalog: None,
            settings: None,
        }
    }

    /// Sets the catalog that `+init=` codes are looked up in.
    #[must_use]
    pub const fn with_catalog(mut self, catalog: &'a dyn Catalog) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Sets the PROJ4 init rules and the search paths for init files. Without
    /// settings, the rules are off and there are no paths.
    #[must_use]
    pub const fn with_settings(mut self, settings: &'a Settings) -> Self {
        self.settings = Some(settings);
        self
    }

    /// Reads a CRS.
    ///
    /// # Errors
    /// Returns an error if the text is not a PROJ string, if a parameter has a
    /// wrong value, or if the text does not describe a CRS.
    pub fn read(&self, text: &str) -> Result<Outcome<Crs>, ParseError> {
        let parsed = ProjString::parse(text)?;
        if parsed.steps.iter().any(|step| step.is_init) {
            return match parsed.steps.as_slice() {
                [step] if !step.is_inverted => self.read_init(&parsed.title, step),
                _ => Err(not_a_crs()),
            };
        }
        let mut parameters = Parameters::new(&parsed, text);
        if let Some(catalog) = self.catalog {
            parameters.correct_towgs84(catalog).map_err(|_| {
                ParseError::new(
                    crate::TextFormat::ProjString,
                    0,
                    ParseErrorKind::CatalogFailed,
                )
            })?;
        }
        let has_height_unit = ["vunits", "vto_meter"]
            .iter()
            .any(|key| !parameters.global(key).is_empty());
        let value = if parameters.steps.is_empty() && has_height_unit {
            height_crs(&parameters)?
        } else {
            let structure = Structure::of(&parameters);
            check(&mut parameters, text.contains("proj=pipeline"))?;
            let structure = structure.ok_or_else(not_a_crs)?;
            // The first run finds out which parameters have a meaning.
            structure.build(&parameters)?;
            structure.build(&parameters)?
        };
        Ok(Outcome {
            value,
            warnings: Vec::new(),
        })
    }
}

fn not_a_crs() -> ParseError {
    error(ParseErrorKind::NeedsCatalogOrOperation)
}

/// Checks the values as upstream does when it creates the operation, and removes
/// the parameters that a single step does not read.
fn check(parameters: &mut Parameters, is_pipeline: bool) -> Result<(), ParseError> {
    fn pairs<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<(&'a str, &'a str)> {
        entries
            .map(|entry| (entry.key.as_str(), entry.value.as_str()))
            .collect()
    }
    let Parameters { globals, steps, .. } = &*parameters;
    if steps.is_empty() || globals.iter().any(|entry| entry.key == "proj") {
        return Err(invalid("proj"));
    }
    let mut is_read = Vec::new();
    if is_pipeline {
        let all = globals
            .iter()
            .chain(steps.iter().flat_map(|step| &step.entries));
        set_up("pipeline", &pairs(all)).map_err(error)?;
        // Upstream keeps every parameter of a pipeline with one step.
        is_read = steps
            .iter()
            .flat_map(|step| &step.entries)
            .map(|_| true)
            .collect();
    }
    for step in steps {
        let own = pairs(step.entries.iter().chain(globals));
        let is_read_by_step = set_up(&step.name, &own).map_err(error)?;
        if !is_pipeline {
            is_read = is_read_by_step;
        }
    }

    if let [step] = parameters.steps.as_mut_slice() {
        keep_read(step, &is_read);
        parameters.text = text_of(step);
        if step.name == "somerc" {
            add_azimuth(step);
        }
    }
    Ok(())
}

fn keep_read(step: &mut StepEntries, is_read: &[bool]) {
    let has_grid = step
        .entries
        .iter()
        .any(|entry| entry.key.eq_ignore_ascii_case("geoidgrids"));
    let is_krovak = matches!(step.name.as_str(), "krovak" | "mod_krovak");
    let mut known: Vec<Entry> = Vec::new();
    for (entry, is_read) in step.entries.drain(..).zip(is_read) {
        let has_meaning = match entry.key.as_str() {
            "alpha" if is_krovak => true,
            "geoid_crs" if has_grid => true,
            _ => *is_read,
        };
        if has_meaning && known.iter().all(|other| other.key != entry.key) {
            known.push(entry);
        }
    }
    step.entries = known;
}

/// Writes a step as a PROJ string.
fn text_of(step: &StepEntries) -> String {
    let mut text = format!("+proj={}", step.name);
    for entry in &step.entries {
        text.push_str(" +");
        text.push_str(&entry.key);
        if !entry.value.is_empty() {
            text.push('=');
            match double_quote_string_param_if_needed(&entry.value) {
                Some(quoted) => text.push_str(&quoted),
                None => text.push_str(&entry.value),
            }
        }
    }
    text
}

/// `+proj=somerc` is an oblique Mercator with a fixed azimuth.
fn add_azimuth(step: &mut StepEntries) {
    let find = |key: &str| {
        step.entries
            .iter()
            .find(|entry| entry.key.eq_ignore_ascii_case(key))
    };
    if ["alpha", "gamma", "lonc"]
        .iter()
        .all(|key| find(key).is_none())
    {
        let longitude = find("lon_0").map_or_else(String::new, |entry| entry.value.clone());
        step.entries.extend([
            Entry::new("alpha", "90"),
            Entry::new("gamma", "90"),
            Entry::new("lonc", &longitude),
        ]);
    }
}

/// Which steps form a CRS, and what they mean.
#[derive(Clone, Copy)]
enum Structure {
    Geocentric {
        unit_convert: Option<usize>,
    },
    Topocentric,
    Geographic {
        unit_convert: Option<usize>,
        axis_swap: Option<usize>,
    },
    Projected {
        /// The step of the base. The same as `step` if there is no other.
        base: usize,
        base_unit_convert: Option<usize>,
        base_axis_swap: Option<usize>,
        step: usize,
        unit_convert: Option<usize>,
        axis_swap: Option<usize>,
    },
}

impl Structure {
    /// Returns `None` if the steps do not form a CRS.
    fn of(parameters: &Parameters) -> Option<Self> {
        let steps = &parameters.steps;
        let first = steps.first()?;
        let is_single = steps.len() == 1;
        let is_crs = if is_single {
            parameters.get(0, "type") == "crs"
        } else {
            parameters.global("type") == "crs"
        };
        let has_unit_step = steps.len() == 2 && parameters.name(1) == "unitconvert";
        if is_geocentric(&first.name)
            && !first.is_inverted
            && (is_single && is_crs || has_unit_step)
        {
            return Some(Self::Geocentric {
                unit_convert: has_unit_step.then_some(1),
            });
        }
        if !is_crs {
            return None;
        }
        if is_single && first.name == "topocentric" {
            return Some(Self::Topocentric);
        }
        Self::of_several(steps)
    }

    fn of_several(steps: &[StepEntries]) -> Option<Self> {
        let mut geographic = None;
        let mut projected = None;
        let mut unit_converts = [None, None];
        let mut axis_swaps = [None, None];
        for (index, step) in steps.iter().enumerate() {
            let place = if is_geographic(&step.name) {
                &mut geographic
            } else if step.name.eq_ignore_ascii_case("unitconvert") {
                unit_converts.iter_mut().find(|place| place.is_none())?
            } else if step.name.eq_ignore_ascii_case("axisswap") {
                axis_swaps.iter_mut().find(|place| place.is_none())?
            } else if is_projection(&step.name) {
                &mut projected
            } else {
                return None;
            };
            if place.replace(index).is_some() {
                return None;
            }
        }
        let is_inverted = |step: usize| steps.get(step).is_some_and(|step| step.is_inverted);
        let Some(step) = projected else {
            let is_one = |places: [Option<usize>; 2]| places[1].is_none();
            let is_crs = geographic == Some(0)
                && !is_inverted(0)
                && is_one(unit_converts)
                && is_one(axis_swaps);
            return is_crs.then_some(Self::Geographic {
                unit_convert: unit_converts[0],
                axis_swap: axis_swaps[0],
            });
        };
        if is_inverted(step) || geographic.is_some_and(|base| base + 1 != step) {
            return None;
        }
        let base = geographic.unwrap_or(step);
        // A step before the base belongs to the base.
        let split = |[first, second]: [Option<usize>; 2]| match first {
            Some(first) if first >= base => (None, Some(first)),
            first => (first, second),
        };
        let (base_unit_convert, unit_convert) = split(unit_converts);
        let (base_axis_swap, axis_swap) = split(axis_swaps);
        Some(Self::Projected {
            base,
            base_unit_convert,
            base_axis_swap,
            step,
            unit_convert,
            axis_swap,
        })
    }

    fn build(self, parameters: &Parameters) -> Result<Crs, ParseError> {
        let (step, crs) = match self {
            Self::Geocentric { unit_convert } => {
                (0, geocentric_crs(parameters, 0, unit_convert)?.into())
            }
            Self::Topocentric => {
                let projection = Projection {
                    parameters,
                    step: 0,
                    unit_convert: None,
                    axis_swap: None,
                };
                (0, projection.build(geocentric_crs(parameters, 0, None)?)?)
            }
            Self::Geographic {
                unit_convert,
                axis_swap,
            } => {
                let crs = geodetic_crs(parameters, 0, unit_convert, axis_swap, false)?;
                (0, crs.into())
            }
            Self::Projected {
                base,
                base_unit_convert,
                base_axis_swap,
                step,
                unit_convert,
                axis_swap,
            } => {
                let base = geodetic_crs(parameters, base, base_unit_convert, base_axis_swap, true)?;
                let projection = Projection {
                    parameters,
                    step,
                    unit_convert,
                    axis_swap,
                };
                (step, projection.build(base)?)
            }
        };
        with_transformations(parameters, step, crs)
    }
}

/// Whether an operation counts as a projection.
fn is_projection(operation: &str) -> bool {
    const OTHERS: [&str; 7] = [
        "pipeline",
        "geoc",
        "deformation",
        "helmert",
        "hgridshift",
        "molodensky",
        "vgridshift",
    ];
    operation == "etmerc"
        || operation == "utm"
        || MethodMapping::from_proj_name(operation).next().is_some()
        || !OTHERS.contains(&operation) && operations::own_names(operation).is_some()
}
