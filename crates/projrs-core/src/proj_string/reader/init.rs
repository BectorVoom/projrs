// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/init.cpp

//! Strings with `+init=authority:code`.
//!
//! `epsg` and `IGNF` codes come from the catalog, unless an init file with that
//! name is in the search paths. Other names always come from an init file.

use crate::catalog::{AuthorityCode, Catalog, CatalogError};
use crate::conversion::codes;
use crate::coordinate_system::CoordinateSystem;
use crate::crs::{Crs, GeodeticCrs, ProjectedCrs};
use crate::object::{ObjectDomain, ObjectProperties};
use crate::parse_error::{Outcome, ParseError, ParseErrorKind};
use crate::proj_string::steps::{double_quote_string_param_if_needed, shrink_text};
use crate::proj_string::{Parameter, ProjString, ProjStringExport, ProjStringOptions, Step};
use crate::settings::Settings;
use crate::unit::UnitOfMeasure;

use super::parameters::error;
use super::{ProjStringReader, not_a_crs};

/// The longest line of an init file.
const MAX_LINE_LENGTH: usize = 1000;

impl ProjStringReader<'_> {
    /// Reads a string that is one `+init=` step.
    pub(super) fn read_init(&self, title: &str, step: &Step) -> Result<Outcome<Crs>, ParseError> {
        let name = step.name.as_str();
        let is_code = ["epsg:", "IGNF:"].iter().any(|prefix| {
            name.get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        });
        if is_code {
            let has_rules = self
                .settings
                .is_some_and(|settings| settings.resolve_proj4_init_rules(false));
            if !has_rules {
                return Err(error(ParseErrorKind::InitRulesDisabled));
            }
            let file = name.split(':').next().unwrap_or_default();
            if self.init_file(file).is_none() {
                return self.read_code(title, step);
            }
        }
        self.read_file(title, step)
    }

    /// Reads an `+init=` step with a code of the catalog.
    fn read_code(&self, title: &str, step: &Step) -> Result<Outcome<Crs>, ParseError> {
        let catalog = self.catalog.ok_or_else(not_a_crs)?;
        let crs = find(catalog, &step.name)?;
        let is_plain = |parameter: &Parameter| match parameter.key.as_str() {
            "over" | "wktext" | "no_defs" => true,
            "type" => parameter.value.as_deref() == Some("crs"),
            _ => false,
        };
        if step.parameters.iter().all(is_plain) {
            let has_over = step.parameters.iter().any(|entry| entry.key == "over");
            return Ok(Outcome {
                value: with_easting_first(crs, title, has_over)?,
                warnings: Vec::new(),
            });
        }

        // The parameters of the string come first, so they win.
        let mut expanded = title_text(title);
        add_parameters(&mut expanded, &step.parameters);
        let definition = crs
            .to_proj_string(&ProjStringOptions::new())
            .map_err(|problem| error(ParseErrorKind::Object(problem)))?;
        expanded.push(' ');
        expanded.push_str(&definition);
        ProjStringReader::new().read(&expanded)
    }

    /// Reads an `+init=` step that an init file defines.
    fn read_file(&self, title: &str, step: &Step) -> Result<Outcome<Crs>, ParseError> {
        ProjStringReader::new().read(&self.expand_file(title, step)?)
    }

    /// The string that an init file gives for a text that is one `+init=` step,
    /// if there is such a file.
    pub(crate) fn expanded_init(&self, text: &str) -> Option<String> {
        let parsed = ProjString::parse(text).ok()?;
        match parsed.steps.as_slice() {
            [step] if step.is_init && !step.is_inverted => {
                self.expand_file(&parsed.title, step).ok()
            }
            _ => None,
        }
    }

    fn expand_file(&self, title: &str, step: &Step) -> Result<String, ParseError> {
        let cannot_expand = || error(ParseErrorKind::CannotExpandInit);
        let (file, section) = step.name.rsplit_once(':').ok_or_else(cannot_expand)?;
        let content = self.init_file(file).ok_or_else(cannot_expand)?;
        let definition = find_section(&content, section).ok_or_else(cannot_expand)?;
        let definition = shrink_text(&definition);
        if definition.is_empty() {
            return Err(cannot_expand());
        }
        let mut expanded = title_text(title);
        for word in words(&definition) {
            // Upstream does not expand a second level.
            if word.starts_with("init=") {
                return Err(not_a_crs());
            }
            if !expanded.is_empty() {
                expanded.push(' ');
            }
            expanded.push_str(word);
        }
        add_parameters(&mut expanded, &step.parameters);
        Ok(expanded)
    }

    /// The content of an init file: a path, or a name that the settings find.
    fn init_file(&self, name: &str) -> Option<String> {
        // Without settings there are no search paths, so only a path is read.
        let bytes = match self.settings {
            Some(settings) => settings.read_file(name),
            None => Settings::new().read_file(name),
        }?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// The CRS of `authority:code`, as upstream reads this text from a user.
fn find(catalog: &dyn Catalog, name: &str) -> Result<Crs, ParseError> {
    let not_found = || error(ParseErrorKind::InitCodeNotFound);
    let failure = |problem: CatalogError| match problem {
        CatalogError::NotFound { .. } => not_found(),
        _ => error(ParseErrorKind::CatalogFailed),
    };
    let (authority, code) = name.split_once(':').ok_or_else(not_found)?;
    if code.contains(':') || name.contains(' ') {
        return Err(not_found());
    }
    let known = ["EPSG", "ESRI", "PROJ"]
        .into_iter()
        .find(|known| authority.eq_ignore_ascii_case(known));
    let get = |authority: &str| catalog.crs(&AuthorityCode::new(authority, code));
    let first = match get(known.unwrap_or(authority)) {
        Ok(crs) => return Ok(crs),
        Err(problem) => problem,
    };
    // A common wrong code for Web Mercator.
    if known == Some("EPSG") && code == "102100" {
        return get("ESRI").map_err(failure);
    }
    let versions = catalog
        .versioned_authorities_from_name(authority)
        .map_err(failure)?;
    versions
        .iter()
        .find_map(|version| get(version).ok())
        .ok_or_else(|| failure(first))
}

/// A geographic or projected CRS with the axis order of PROJ 4: longitude or
/// easting first. Other CRSs stay as they are.
fn with_easting_first(crs: Crs, title: &str, has_over: bool) -> Result<Crs, ParseError> {
    let name = if title.is_empty() {
        crs.properties().name()
    } else {
        title
    };
    let properties = ObjectProperties::new(name);
    let extent = crs
        .domains()
        .first()
        .and_then(|domain| domain.domain_of_validity())
        .map(|extent| ObjectDomain::new(None, Some(extent.clone())));
    let object_error = |problem| error(ParseErrorKind::Object(problem));
    Ok(match &crs {
        Crs::Geodetic(geodetic) if geodetic.is_geographic() => {
            let system = match geodetic.coordinate_system().axes() {
                [_, _, height] => CoordinateSystem::longitude_latitude_height(
                    UnitOfMeasure::DEGREE,
                    height.unit().clone(),
                ),
                _ => CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
            };
            let mut result = GeodeticCrs::new(properties, geodetic.datum().clone(), system)
                .map_err(object_error)?
                .with_over(has_over);
            if let Some(extent) = extent {
                result = result.with_domain(extent);
            }
            result.into()
        }
        Crs::Projected(projected)
            if projected.conversion().method().epsg_code()
                != Some(codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED) =>
        {
            let axes = projected.coordinate_system().axes();
            let unit = axes
                .first()
                .map_or(UnitOfMeasure::METRE, |axis| axis.unit().clone());
            let mut result = ProjectedCrs::new(
                properties,
                projected.base().clone(),
                projected.conversion().clone(),
                CoordinateSystem::easting_northing(unit),
            )
            .map_err(object_error)?
            .with_over(has_over);
            if let Some(extent) = extent {
                result = result.with_domain(extent);
            }
            result.into()
        }
        _ => crs,
    })
}

fn quoted(value: &str) -> String {
    double_quote_string_param_if_needed(value).unwrap_or_else(|| value.to_owned())
}

/// The start of an expanded string.
fn title_text(title: &str) -> String {
    if title.is_empty() {
        String::new()
    } else {
        format!("title={}", quoted(title))
    }
}

fn add_parameters(text: &mut String, parameters: &[Parameter]) {
    for parameter in parameters {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push('+');
        text.push_str(&parameter.key);
        if let Some(value) = parameter.value.as_deref().filter(|value| !value.is_empty()) {
            text.push('=');
            text.push_str(&quoted(value));
        }
    }
}

/// A line without its comment, and without spaces and `;` at its ends.
fn chomp(line: &str) -> &str {
    let line = line.split('#').next().unwrap_or_default();
    line.trim_matches(|c: char| c == ';' || c.is_ascii_whitespace() || c == '\x0B')
}

/// The parameters that a section of an init file defines, or `None` if the file
/// has no such section.
#[must_use]
pub fn init_file_words(content: &str, section: &str) -> Option<Vec<String>> {
    let definition = shrink_text(&find_section(content, section)?);
    let words = words(&definition).into_iter().map(str::to_owned).collect();
    Some(words)
}

/// The text of the section `<name>` of an init file, up to the next `<`.
fn find_section(content: &str, name: &str) -> Option<String> {
    let start = format!("<{name}>");
    let mut lines = content.split(['\r', '\n']);
    let mut text = loop {
        let line = lines.next()?;
        if line.len() > MAX_LINE_LENGTH {
            return None;
        }
        if let Some(rest) = chomp(line).strip_prefix(&start) {
            break rest.to_owned();
        }
    };
    loop {
        if let Some(end) = text.find('<') {
            text.truncate(end);
            return Some(text);
        }
        match lines.next() {
            Some(line) if line.len() <= MAX_LINE_LENGTH => {
                text.push(' ');
                text.push_str(chomp(line));
            }
            _ => return Some(text),
        }
    }
}

/// The parameters of a definition, split as upstream's `pj_mkparam_ws` does:
/// spaces in quotes do not split.
fn words(definition: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut rest = definition.trim_start();
    while !rest.is_empty() {
        let word = rest.strip_prefix('+').unwrap_or(rest);
        let mut in_string = false;
        let mut end = word.len();
        let mut characters = word.char_indices().peekable();
        while let Some((index, character)) = characters.next() {
            let quote_follows = characters.peek().is_some_and(|&(_, next)| next == '"');
            if in_string {
                if character == '"' && quote_follows {
                    characters.next();
                } else if character == '"' {
                    in_string = false;
                }
            } else if character == '=' && quote_follows {
                characters.next();
                in_string = true;
            } else if character.is_ascii_whitespace() {
                end = index;
                break;
            }
        }
        let (first, after) = word.split_at(end);
        words.push(first);
        rest = after.trim_start();
    }
    words
}
