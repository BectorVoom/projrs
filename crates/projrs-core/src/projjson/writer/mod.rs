// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/common.cpp
// Upstream: PROJ/src/iso19111/metadata.cpp
// Upstream: PROJ/src/proj_json_streaming_writer.cpp

//! Writes objects as PROJJSON.

mod coordinate_metadata;
mod crs;
mod datum;
mod operation;

use std::fmt::Write as _;
use std::mem::take;

use super::ProjJsonOptions;
use crate::metadata::Identifier;
use crate::number_format::{format_number_with, leading_integer, parse_number};
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

/// Objects that can be written as PROJJSON.
pub trait ProjJsonExport {
    /// Adds the object to a text.
    #[doc(hidden)]
    fn write_projjson(&self, writer: &mut ProjJsonWriter<'_>);

    /// Writes the object as PROJJSON.
    fn to_projjson(&self, options: &ProjJsonOptions) -> String {
        let mut writer = ProjJsonWriter::new(options);
        self.write_projjson(&mut writer);
        writer.text
    }
}

/// An open object of the model, such as a datum.
#[derive(Clone, Copy)]
struct Level {
    /// This object or one around it has an identifier.
    has_id: bool,
    writes_id: bool,
}

/// The text so far, and what the next objects need to know about it.
#[allow(clippy::struct_excessive_bools)] // Each one is independent of the others.
pub struct ProjJsonWriter<'a> {
    options: &'a ProjJsonOptions,
    text: String,
    /// For each open bracket, whether something follows it.
    has_child: Vec<bool>,
    /// A key was written, so its value comes next.
    is_after_key: bool,
    levels: Vec<Level>,
    /// The next object writes its identifier, even inside one that has one.
    allows_next_id: bool,
    /// The place of the next object tells its type.
    omits_next_type: bool,
    is_abridged: bool,
    writes_abridged_source: bool,
}

impl<'a> ProjJsonWriter<'a> {
    const fn new(options: &'a ProjJsonOptions) -> Self {
        Self {
            options,
            text: String::new(),
            has_child: Vec::new(),
            is_after_key: false,
            levels: Vec::new(),
            allows_next_id: false,
            omits_next_type: false,
            is_abridged: false,
            writes_abridged_source: false,
        }
    }

    fn new_line(&mut self) {
        if self.options.is_multi_line {
            let spaces = self.options.indentation * self.has_child.len();
            self.text.push('\n');
            self.text.extend(std::iter::repeat_n(' ', spaces));
        }
    }

    /// Writes what separates a value or key from the one before.
    fn separate(&mut self) {
        if take(&mut self.is_after_key) {
            return;
        }
        let Some(has_child) = self.has_child.last_mut() else {
            return;
        };
        if std::mem::replace(has_child, true) {
            self.text.push(',');
        }
        self.new_line();
    }

    fn brackets(&mut self, open: char, close: char, contents: impl FnOnce(&mut Self)) {
        self.separate();
        self.text.push(open);
        self.has_child.push(false);
        contents(self);
        if self.has_child.pop() == Some(true) {
            self.new_line();
        }
        self.text.push(close);
    }

    /// Writes a JSON object that is no object of the model.
    fn group(&mut self, contents: impl FnOnce(&mut Self)) {
        self.brackets('{', '}', contents);
    }

    fn array(&mut self, contents: impl FnOnce(&mut Self)) {
        self.brackets('[', ']', contents);
    }

    /// Writes an object of the model.
    fn object(&mut self, kind: Option<&str>, has_id: bool, contents: impl FnOnce(&mut Self)) {
        let parent_has_id = self.levels.last().is_some_and(|level| level.has_id);
        let is_outermost = self.levels.is_empty();
        self.group(|w| {
            let options = w.options;
            if is_outermost && !options.schema.is_empty() {
                w.text_member("$schema", &options.schema);
            }
            if let Some(kind) = kind.filter(|_| !w.omits_next_type) {
                w.text_member("type", kind);
            }
            w.omits_next_type = false;
            w.levels.push(Level {
                has_id: has_id || parent_has_id,
                writes_id: take(&mut w.allows_next_id) || !parent_has_id,
            });
            contents(w);
            w.levels.pop();
        });
    }

    fn writes_id(&self) -> bool {
        self.levels.last().is_none_or(|level| level.writes_id)
    }

    fn quoted(&mut self, text: &str) {
        self.text.push('"');
        for character in text.chars() {
            match character {
                '"' => self.text.push_str("\\\""),
                '\\' => self.text.push_str("\\\\"),
                '\u{8}' => self.text.push_str("\\b"),
                '\u{c}' => self.text.push_str("\\f"),
                '\n' => self.text.push_str("\\n"),
                '\r' => self.text.push_str("\\r"),
                '\t' => self.text.push_str("\\t"),
                control if control < ' ' => {
                    // Writing to a `String` never fails.
                    let _ = write!(self.text, "\\u{:04X}", u32::from(control));
                }
                other => self.text.push(other),
            }
        }
        self.text.push('"');
    }

    fn key(&mut self, key: &str) {
        self.separate();
        self.quoted(key);
        self.text.push(':');
        if self.options.is_multi_line {
            self.text.push(' ');
        }
        self.is_after_key = true;
    }

    fn raw(&mut self, text: &str) {
        self.separate();
        self.text.push_str(text);
    }

    fn string(&mut self, text: &str) {
        self.separate();
        self.quoted(text);
    }

    fn text_member(&mut self, key: &str, text: &str) {
        self.key(key);
        self.string(text);
    }

    fn number_with(&mut self, value: f64, digits: usize) {
        if value.is_nan() {
            self.string("NaN");
        } else if value.is_infinite() {
            self.string(if value > 0.0 { "Infinity" } else { "-Infinity" });
        } else {
            // Integers are written in full, even if they have more digits.
            let is_integer = value.fract() == 0.0
                && value >= f64::from(i32::MIN)
                && value <= f64::from(i32::MAX);
            let digits = if is_integer { 15 } else { digits };
            self.raw(&format_number_with(value, digits));
        }
    }

    fn number_member(&mut self, key: &str, value: f64) {
        self.key(key);
        self.number_with(value, 15);
    }

    /// Writes a number with all digits that upstream gives. It asks for 18, but
    /// its formatter never gives more than 16.
    fn precise_member(&mut self, key: &str, value: f64) {
        self.key(key);
        self.number_with(value, 16);
    }

    /// Writes a number, and its unit if it is not the usual one.
    fn measure_member(&mut self, key: &str, measure: &Measure, usual: &UnitOfMeasure) {
        self.key(key);
        if measure.unit() == usual {
            self.number_with(measure.value(), 15);
        } else {
            self.object(None, false, |w| {
                w.number_member("value", measure.value());
                w.key("unit");
                measure.unit().write_projjson(w);
            });
        }
    }

    /// Writes a code as a number if it starts with one.
    fn code_member(&mut self, code: &str) {
        self.key("code");
        match leading_integer(code) {
            Some(number) => self.raw(&number.to_string()),
            None => self.string(code),
        }
    }

    fn name_member(&mut self, properties: &ObjectProperties) {
        let name = match properties.name() {
            "" => "unnamed",
            name => name,
        };
        self.text_member("name", name);
    }

    /// Writes an object whose type its place tells.
    fn untyped_member(&mut self, key: &str, object: &impl ProjJsonExport) {
        self.key(key);
        self.omits_next_type = true;
        object.write_projjson(self);
    }

    /// Writes the identifiers, whatever is around them.
    fn ids(&mut self, properties: &ObjectProperties) {
        let mut ids = properties.identifiers().iter().filter(|id| {
            let has_space = id.code_space().is_some_and(|space| !space.is_empty());
            has_space && !id.code().is_empty()
        });
        match (ids.next(), ids.next()) {
            (None, _) => {}
            (Some(id), None) => {
                self.key("id");
                id.write_projjson(self);
            }
            (Some(first), Some(second)) => {
                self.key("ids");
                self.array(|w| {
                    for id in [first, second].into_iter().chain(ids) {
                        id.write_projjson(w);
                    }
                });
            }
        }
    }

    fn ids_if_needed(&mut self, properties: &ObjectProperties) {
        if self.writes_id() {
            self.ids(properties);
        }
    }

    /// Writes the uses, identifiers, and remarks.
    fn ending(&mut self, properties: &ObjectProperties, domains: &[ObjectDomain]) {
        // Only the outermost object has uses.
        if self.levels.len() == 1 {
            match domains {
                [] => {}
                [domain] => self.domain(domain),
                _ => {
                    self.key("usages");
                    self.array(|w| {
                        for domain in domains {
                            w.group(|w| w.domain(domain));
                        }
                    });
                }
            }
        }
        self.ids_if_needed(properties);
        if !properties.remarks().is_empty() {
            self.text_member("remarks", properties.remarks());
        }
    }

    fn domain(&mut self, domain: &ObjectDomain) {
        if let Some(scope) = domain.scope() {
            self.text_member("scope", scope);
        }
        let Some(extent) = domain.domain_of_validity() else {
            return;
        };
        if let Some(area) = extent.description() {
            self.text_member("area", area);
        }
        if let [bounds] = extent.geographic_elements() {
            self.key("bbox");
            self.group(|w| {
                w.number_member("south_latitude", bounds.south());
                w.number_member("west_longitude", bounds.west());
                w.number_member("north_latitude", bounds.north());
                w.number_member("east_longitude", bounds.east());
            });
        }
        if let [heights] = extent.vertical_elements() {
            self.key("vertical_extent");
            self.group(|w| {
                w.number_member("minimum", heights.minimum());
                w.number_member("maximum", heights.maximum());
                if heights.unit() != &UnitOfMeasure::METRE {
                    w.key("unit");
                    heights.unit().write_projjson(w);
                }
            });
        }
        if let [times] = extent.temporal_elements() {
            self.key("temporal_extent");
            self.group(|w| {
                w.text_member("start", times.start());
                w.text_member("end", times.stop());
            });
        }
    }
}

fn has_id(properties: &ObjectProperties) -> bool {
    !properties.identifiers().is_empty()
}

impl ProjJsonExport for Identifier {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let original = self.code_space().unwrap_or_default();
        let source = w.options.source.as_deref();
        let split = source.and_then(|source| source.split_authority(original));
        let (code_space, version) = match &split {
            Some((authority, version)) => (authority.as_str(), Some(version.as_str())),
            None => (original, self.version()),
        };
        w.object(None, false, |w| {
            w.text_member("authority", code_space);
            w.code_member(self.code());
            if let Some(version) = version.filter(|version| !version.is_empty()) {
                w.key("version");
                if parse_number(version).is_some() {
                    w.raw(version);
                } else {
                    w.string(version);
                }
            }
            if let Some(title) = self.authority().and_then(|authority| authority.title())
                && title != original
            {
                w.text_member("authority_citation", title);
            }
            if let Some(uri) = self.uri() {
                w.text_member("uri", uri);
            }
        });
    }
}

impl ProjJsonExport for UnitOfMeasure {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let has_id = !self.code_space().is_empty();
        w.object(None, has_id, |w| {
            let kind = match self.kind() {
                UnitKind::Linear => "LinearUnit",
                UnitKind::Angular => "AngularUnit",
                UnitKind::Scale => "ScaleUnit",
                UnitKind::Time => "TimeUnit",
                UnitKind::Parametric => "ParametricUnit",
                _ => "Unit",
            };
            w.text_member("type", kind);
            w.text_member("name", self.name());
            w.number_member("conversion_factor", self.conversion_to_si());
            if has_id && w.writes_id() {
                w.key("id");
                w.object(None, false, |w| {
                    w.text_member("authority", self.code_space());
                    w.code_member(self.code());
                });
            }
        });
    }
}

impl<T: ProjJsonExport> ProjJsonExport for std::sync::Arc<T> {
    fn write_projjson(&self, writer: &mut ProjJsonWriter<'_>) {
        (**self).write_projjson(writer);
    }
}
