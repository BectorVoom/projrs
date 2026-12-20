// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/common.cpp
// Upstream: PROJ/src/iso19111/metadata.cpp

//! Writes objects as WKT.

mod conversion;
mod crs;
mod datum;

use std::mem::replace;

use super::{WktAxisRule, WktOptions, WktVersion};
use crate::CoreError;
use crate::crs::{CrsSource, GeodeticCrs};
use crate::metadata::Identifier;
use crate::number_format::{format_number, format_number_with, leading_integer, parse_number};
use crate::object::{DateTime, ObjectDomain, ObjectProperties};
use crate::unit::{UnitKind, UnitOfMeasure};

type Written = Result<(), CoreError>;

/// Objects that can be written as WKT.
pub trait WktExport {
    /// Adds the object to a text.
    #[doc(hidden)]
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError>;

    /// Writes the object as WKT.
    ///
    /// # Errors
    /// Returns [`CoreError::CannotExport`] if this version of WKT cannot hold the
    /// object.
    fn to_wkt(&self, options: &WktOptions) -> Result<String, CoreError> {
        let mut writer = WktWriter::new(options);
        self.write_wkt(&mut writer)?;
        Ok(writer.text)
    }
}

/// The text so far, and what the next nodes need to know about it.
#[allow(clippy::struct_excessive_bools)] // Each one is independent of the others.
pub struct WktWriter<'a> {
    options: &'a WktOptions,
    axis_rule: WktAxisRule,
    text: String,
    /// The number of open nodes.
    depth: usize,
    /// The number of open groups. A group has no node of its own.
    groups: usize,
    /// For each open node or group, whether it already has a child.
    has_child: Vec<bool>,
    /// An open node has an identifier, so inner nodes usually need none.
    has_id: bool,
    /// The outermost node has an identifier.
    outermost_has_id: bool,
    writes_id: bool,
    writes_unit: bool,
    omits_usage: bool,
    linear_unit: UnitOfMeasure,
    angular_unit: UnitOfMeasure,
    is_abridged: bool,
    is_deriving: bool,
    towgs84: Vec<f64>,
    horizontal_grids: String,
    vertical_grids: String,
    /// The horizontal part of the compound CRS that is being written.
    compound_geographic: Option<GeodeticCrs>,
}

impl<'a> WktWriter<'a> {
    fn new(options: &'a WktOptions) -> Self {
        Self {
            options,
            axis_rule: options.axis_rule,
            text: String::new(),
            depth: 0,
            groups: 0,
            has_child: Vec::new(),
            has_id: false,
            outermost_has_id: false,
            writes_id: options.writes_ids,
            writes_unit: true,
            omits_usage: false,
            linear_unit: UnitOfMeasure::METRE,
            angular_unit: UnitOfMeasure::DEGREE,
            is_abridged: false,
            is_deriving: false,
            towgs84: Vec::new(),
            horizontal_grids: String::new(),
            vertical_grids: String::new(),
            compound_geographic: None,
        }
    }

    const fn is_wkt2(&self) -> bool {
        self.options.version.is_wkt2()
    }

    const fn is_2019(&self) -> bool {
        self.options.version.is_2019()
    }

    const fn is_simplified(&self) -> bool {
        self.options.version.is_simplified()
    }

    const fn is_esri(&self) -> bool {
        matches!(self.options.version, WktVersion::Wkt1Esri)
    }

    fn source(&self) -> Option<&'a dyn CrsSource> {
        self.options.source.as_deref().map(|source| source as _)
    }

    const fn writes_id(&self) -> bool {
        self.writes_id && !self.is_esri()
    }

    const fn writes_usage(&self) -> bool {
        self.writes_id() && !self.omits_usage
    }

    /// The identifier of a base CRS is written, unless only the outermost node
    /// may have one.
    const fn writes_base_id(&self) -> bool {
        self.is_2019() && !(self.is_simplified() && self.outermost_has_id)
    }

    fn start_child(&mut self) {
        if let Some(has_child) = self.has_child.last_mut()
            && replace(has_child, true)
        {
            self.text.push(',');
        }
    }

    /// Writes `keyword[...]`. Without a keyword, only the contents are written.
    fn node(
        &mut self,
        keyword: &str,
        has_id: bool,
        contents: impl FnOnce(&mut Self) -> Written,
    ) -> Written {
        let starts_line = self.options.is_multi_line && !keyword.is_empty();
        if !self.has_child.is_empty() {
            self.start_child();
        } else if !self.text.is_empty() {
            self.text.push(',');
            if starts_line {
                self.text.push('\n');
            }
        }
        if starts_line && (self.depth > 0 || self.groups > 0) {
            if !self.text.is_empty() {
                self.text.push('\n');
            }
            let spaces = self.depth * self.options.indentation;
            self.text.extend(std::iter::repeat_n(' ', spaces));
        }
        if !keyword.is_empty() {
            self.text.push_str(keyword);
            self.text.push('[');
        }
        self.depth += 1;
        self.has_child.push(false);

        let is_nested = self.is_wkt2() && self.depth >= 2;
        let writes_id = if is_nested {
            let is_always_identified =
                !self.is_simplified() && matches!(keyword, "METHOD" | "PARAMETER");
            self.options.writes_ids && (is_always_identified || !self.has_id)
        } else {
            self.writes_id()
        };
        let old_writes_id = replace(&mut self.writes_id, writes_id);
        let old_has_id = self.has_id;
        self.has_id |= has_id;
        if self.depth == 1 {
            self.outermost_has_id = has_id;
        }

        contents(self)?;

        self.has_id = old_has_id;
        self.writes_id = old_writes_id;
        self.depth -= 1;
        self.has_child.pop();
        if !keyword.is_empty() {
            self.text.push(']');
        }
        Ok(())
    }

    /// Writes nodes that belong together but have no common node.
    fn group(&mut self, contents: impl FnOnce(&mut Self) -> Written) -> Written {
        let is_outermost = self.depth == 0 && self.groups == 0;
        if is_outermost {
            self.has_child.push(false);
        }
        self.groups += 1;
        contents(self)?;
        self.groups -= 1;
        if is_outermost {
            self.has_child.pop();
        }
        Ok(())
    }

    /// Writes contents with another rule for the axes.
    fn with_axis_rule(
        &mut self,
        rule: WktAxisRule,
        contents: impl FnOnce(&mut Self) -> Written,
    ) -> Written {
        let old = replace(&mut self.axis_rule, rule);
        contents(self)?;
        self.axis_rule = old;
        Ok(())
    }

    fn quoted(&mut self, text: &str) {
        self.start_child();
        self.text.push('"');
        self.text.push_str(&text.replace('"', "\"\""));
        self.text.push('"');
    }

    fn raw(&mut self, text: &str) {
        self.start_child();
        self.text.push_str(text);
    }

    fn number(&mut self, value: f64) {
        self.number_text(value, &format_number(value));
    }

    fn number_with(&mut self, value: f64, digits: usize) {
        self.number_text(value, &format_number_with(value, digits));
    }

    fn number_text(&mut self, value: f64, text: &str) {
        self.start_child();
        if value == 0.0 {
            self.text.push_str(if self.is_esri() { "0.0" } else { "0" });
            return;
        }
        self.text.push_str(&text.replace('e', "E"));
        if self.is_esri() && !text.contains('.') {
            self.text.push_str(".0");
        }
    }

    /// Writes a node with one quoted text.
    fn text_node(&mut self, keyword: &str, text: &str) -> Written {
        self.node(keyword, false, |w| {
            w.quoted(text);
            Ok(())
        })
    }

    /// Writes a node with one number.
    fn number_node(&mut self, keyword: &str, value: f64) -> Written {
        self.node(keyword, false, |w| {
            w.number(value);
            Ok(())
        })
    }

    /// Writes a parameter of WKT 1.
    fn number_parameter(&mut self, name: &str, value: f64) -> Written {
        self.node("PARAMETER", false, |w| {
            w.quoted(name);
            w.number(value);
            Ok(())
        })
    }

    fn extension(&mut self, name: &str, text: &str) -> Written {
        self.node("EXTENSION", false, |w| {
            w.quoted(name);
            w.quoted(text);
            Ok(())
        })
    }

    /// Writes a code as a number if it starts like one.
    fn code(&mut self, code: &str) {
        if leading_integer(code).is_some() {
            self.raw(code);
        } else {
            self.quoted(code);
        }
    }

    fn date(&mut self, date: &DateTime) {
        if date.is_iso_8601() {
            self.raw(date.as_str());
        } else {
            self.quoted(date.as_str());
        }
    }

    /// Writes a unit. Without a keyword, its kind decides.
    fn unit(&mut self, unit: &UnitOfMeasure, keyword: Option<&str>) -> Written {
        let is_wkt2 = self.is_wkt2();
        let uses_short_keyword = !is_wkt2 || self.is_simplified();
        let keyword = keyword.unwrap_or(match unit.kind() {
            UnitKind::Parametric if is_wkt2 => "PARAMETRICUNIT",
            _ if uses_short_keyword => "UNIT",
            UnitKind::Linear => "LENGTHUNIT",
            UnitKind::Angular => "ANGLEUNIT",
            UnitKind::Scale => "SCALEUNIT",
            UnitKind::Time => "TIMEUNIT",
            _ => "UNIT",
        });
        let has_id = !unit.code_space().is_empty();
        self.node(keyword, has_id, |w| {
            w.quoted(if w.is_esri() {
                esri_unit_name(unit.name())
            } else {
                unit.name()
            });
            let factor = unit.conversion_to_si();
            // Some units of time have no conversion factor.
            if !is_wkt2 || unit.kind() != UnitKind::Time || factor != 0.0 {
                w.number(factor);
            }
            if has_id && w.writes_id() {
                w.node(if is_wkt2 { "ID" } else { "AUTHORITY" }, false, |w| {
                    w.quoted(unit.code_space());
                    if is_wkt2 {
                        w.code(unit.code());
                    } else {
                        w.quoted(unit.code());
                    }
                    Ok(())
                })?;
            }
            Ok(())
        })
    }

    fn id(&mut self, id: &Identifier) -> Written {
        let code_space = id.code_space().unwrap_or("");
        if code_space.is_empty() || id.code().is_empty() {
            return Ok(());
        }
        if !self.is_wkt2() {
            return self.node("AUTHORITY", false, |w| {
                w.quoted(code_space);
                w.quoted(id.code());
                Ok(())
            });
        }
        self.node("ID", false, |w| {
            w.quoted(code_space);
            w.code(id.code());
            if let Some(version) = id.version().filter(|version| !version.is_empty()) {
                if parse_number(version).is_some() {
                    w.raw(version);
                } else {
                    w.quoted(version);
                }
            }
            if let Some(title) = id.authority().and_then(|authority| authority.title())
                && title != code_space
            {
                w.text_node("CITATION", title)?;
            }
            if let Some(uri) = id.uri() {
                w.text_node("URI", uri)?;
            }
            Ok(())
        })
    }

    /// Writes all identifiers, or only the first one in WKT 1.
    fn ids(&mut self, properties: &ObjectProperties) -> Written {
        let ids = properties.identifiers();
        let count = if self.is_wkt2() { ids.len() } else { 1 };
        ids.iter().take(count).try_for_each(|id| self.id(id))
    }

    /// Writes the identifiers if this place has any.
    fn ids_if_needed(&mut self, properties: &ObjectProperties) -> Written {
        if self.writes_id() {
            self.ids(properties)
        } else {
            Ok(())
        }
    }

    /// Writes what ends most nodes: uses, identifiers, and remarks.
    fn ending(&mut self, properties: &ObjectProperties, domains: &[ObjectDomain]) -> Written {
        let writes_usage = self.is_wkt2() && self.writes_usage();
        if writes_usage {
            if self.is_2019() {
                for domain in domains {
                    self.node("USAGE", false, |w| w.domain(domain))?;
                }
            } else if let Some(domain) = domains.first() {
                self.domain(domain)?;
            }
        }
        self.ids_if_needed(properties)?;
        if writes_usage && !properties.remarks().is_empty() {
            self.text_node("REMARK", properties.remarks())?;
        }
        Ok(())
    }

    fn domain(&mut self, domain: &ObjectDomain) -> Written {
        if let Some(scope) = domain.scope() {
            self.text_node("SCOPE", scope)?;
        } else if self.is_2019() {
            self.text_node("SCOPE", "unknown")?;
        }
        let Some(extent) = domain.domain_of_validity() else {
            return Ok(());
        };
        if let Some(description) = extent.description() {
            self.text_node("AREA", description)?;
        }
        if let [bounds] = extent.geographic_elements() {
            self.node("BBOX", false, |w| {
                w.number(bounds.south());
                w.number(bounds.west());
                w.number(bounds.north());
                w.number(bounds.east());
                Ok(())
            })?;
        }
        if let [heights] = extent.vertical_elements() {
            self.node("VERTICALEXTENT", false, |w| {
                w.number(heights.minimum());
                w.number(heights.maximum());
                w.unit(heights.unit(), None)
            })?;
        }
        if let [times] = extent.temporal_elements() {
            self.node("TIMEEXTENT", false, |w| {
                w.date(&DateTime::new(times.start()));
                w.date(&DateTime::new(times.stop()));
                Ok(())
            })?;
        }
        Ok(())
    }
}

impl WktExport for UnitOfMeasure {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        writer.unit(self, None)
    }
}

impl WktExport for Identifier {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        writer.id(self)
    }
}

impl WktExport for ObjectDomain {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        writer.domain(self)
    }
}

fn esri_unit_name(name: &str) -> &str {
    const NAMES: [(&str, &str); 3] = [("degree", "Degree"), ("grad", "Grad"), ("metre", "Meter")];
    NAMES
        .iter()
        .find(|(other, _)| other.eq_ignore_ascii_case(name))
        .map_or(name, |(_, esri_name)| esri_name)
}

/// Writes a name as Esri does: every run of other characters than letters,
/// digits, `+`, and `-` becomes an underscore.
fn esri_name(name: &str) -> String {
    for suffix in ["(m)", "(ftUS)", "(E-N)", "(N-E)"] {
        if let Some(start) = name.strip_suffix(suffix) {
            return esri_name(start) + suffix;
        }
    }
    let is_kept = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-');
    name.split(|c| !is_kept(c))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}
