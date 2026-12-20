// Upstream: PROJ/src/iso19111/io.cpp

//! Reads names, identifiers, uses, and units.

use super::{Read, State, checked, child_text, error, number};
use crate::ParseErrorKind;
use crate::metadata::{
    Citation, Extent, GeographicBoundingBox, Identifier, TemporalExtent, VerticalExtent,
};
use crate::number_format::leading_integer;
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::{UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;

const DEPRECATED_SUFFIX: &str = " (deprecated)";

/// What many nodes have besides their own contents.
pub(super) struct Details {
    pub properties: ObjectProperties,
    pub domains: Vec<ObjectDomain>,
    pub version: Option<String>,
}

impl Details {
    /// Adds the uses to an object.
    pub fn add_domains<T>(
        domains: Vec<ObjectDomain>,
        object: T,
        add: fn(T, ObjectDomain) -> T,
    ) -> T {
        domains.into_iter().fold(object, add)
    }
}

/// Reads an identifier. Returns `None` if it has no code.
pub(super) fn identifier(parent: Option<&WktNode>, node: &WktNode) -> Option<Identifier> {
    let [code_space, code, rest @ ..] = node.children() else {
        return None;
    };
    let code_space = code_space.text();
    let code = parent
        .filter(|parent| parent.value() == "CONVERSION" && code_space == Identifier::EPSG)
        .and_then(|parent| southern_utm_code(parent.children().first()?.text()))
        .unwrap_or_else(|| code.text().to_owned());
    let mut id = Identifier::new(code_space, code);
    if let Some(version) = rest.first().filter(|node| node.children().is_empty())
        && !version.text().is_empty()
    {
        id = id.with_version(version.text());
    }
    if let Some(title) = child_text(node, "CITATION") {
        id = id.with_authority(Citation::new(title));
    }
    if let Some(uri) = child_text(node, "URI") {
        id = id.with_uri(uri);
    }
    Some(id)
}

/// Old versions of PROJ wrote a wrong code for the conversions of southern UTM
/// zones.
fn southern_utm_code(name: &str) -> Option<String> {
    const PREFIX: &str = "UTM Zone ";
    let start = name.get(..PREFIX.len())?;
    if !start.eq_ignore_ascii_case(PREFIX) || !name.contains('S') {
        return None;
    }
    let zone = leading_integer(name.get(PREFIX.len()..)?)?;
    (1..=60).contains(&zone).then(|| (16100 + zone).to_string())
}

impl State {
    /// Reads the name, identifiers, remarks, and uses of a node.
    pub(super) fn details(&mut self, node: &WktNode) -> Read<Details> {
        let mut ids = Vec::new();
        for child in node.children() {
            if child.is_one_of(&["ID", "AUTHORITY"]) {
                match identifier(Some(node), child) {
                    Some(id) => ids.push(id),
                    None => self.warn(child, ParseErrorKind::NotEnoughChildren)?,
                }
            }
        }
        let mut properties = ObjectProperties::default();
        if let Some(first) = node.children().first() {
            let name = first.text();
            let mut name = match name.strip_suffix(DEPRECATED_SUFFIX) {
                Some(name) => {
                    properties = properties.with_deprecated(true);
                    name
                }
                None => name,
            };
            if ids.is_empty()
                && let Some((start, code)) = name.split_once(" (EPSG ID ")
                && let Some(code) = code.strip_suffix(')')
            {
                name = start;
                ids.push(Identifier::new(Identifier::EPSG, code));
            }
            if node.is_one_of(&["GEOGCS"]) && name.starts_with("GCS_") {
                self.is_esri = true;
                name = match name {
                    "GCS_WGS_1984" => "WGS 84",
                    "GCS_unknown" => "unknown",
                    _ => name,
                };
            } else if self.is_esri && node.is_one_of(&["SPHEROID"]) && name == "WGS_1984" {
                name = "WGS 84";
                if ids.is_empty() {
                    ids.push(Identifier::new(Identifier::EPSG, 7030));
                }
            }
            properties = properties.with_name(name);
        }
        properties = ids.into_iter().fold(properties, ObjectProperties::with_id);
        if let Some(text) = single_text(node, "REMARK")? {
            properties = properties.with_remarks(text);
        }
        let mut domains = Vec::new();
        for usage in node.children_named("USAGE") {
            let domain = self.domain(usage)?;
            domains.push(domain.ok_or_else(|| error(usage, ParseErrorKind::NotEnoughChildren))?);
        }
        if domains.is_empty() {
            domains.extend(self.domain(node)?);
        }
        Ok(Details {
            properties,
            domains,
            version: single_text(node, "VERSION")?.map(str::to_owned),
        })
    }

    /// Only the name, identifiers, and remarks.
    pub(super) fn properties(&mut self, node: &WktNode) -> Read<ObjectProperties> {
        self.details(node).map(|details| details.properties)
    }

    fn domain(&mut self, node: &WktNode) -> Read<Option<ObjectDomain>> {
        let keywords = ["SCOPE", "AREA", "BBOX", "VERTICALEXTENT", "TIMEEXTENT"];
        if node.child_of(&keywords).is_none() {
            return Ok(None);
        }
        let scope = child_text(node, "SCOPE").map(str::to_owned);
        // Upstream reads the other extents only together with one of these.
        let extent = if node.child_of(&["AREA", "BBOX"]).is_some() {
            Some(self.extent(node)?)
        } else {
            None
        };
        Ok(Some(ObjectDomain::new(scope, extent)))
    }

    fn extent(&mut self, node: &WktNode) -> Read<Extent> {
        let wrong_count = |node| error(node, ParseErrorKind::WrongChildCount);
        let mut bounds = Vec::new();
        if let Some(node) = node.child("BBOX") {
            let [south, west, north, east] = node.children() else {
                return Err(wrong_count(node));
            };
            bounds.push(checked(
                node,
                GeographicBoundingBox::new(
                    number(west)?,
                    number(south)?,
                    number(east)?,
                    number(north)?,
                ),
            )?);
        }
        let mut heights = Vec::new();
        if let Some(node) = node.child("VERTICALEXTENT") {
            let (minimum, maximum, unit) = match node.children() {
                [minimum, maximum] => (minimum, maximum, UnitOfMeasure::METRE),
                [minimum, maximum, unit] => (minimum, maximum, self.unit(unit, UnitKind::Linear)?),
                _ => return Err(wrong_count(node)),
            };
            heights.push(VerticalExtent::new(
                number(minimum)?,
                number(maximum)?,
                unit,
            ));
        }
        let mut times = Vec::new();
        if let Some(node) = node.child("TIMEEXTENT") {
            let [start, stop] = node.children() else {
                return Err(wrong_count(node));
            };
            times.push(TemporalExtent::new(start.text(), stop.text()));
        }
        let description = single_text(node, "AREA")?.map(str::to_owned);
        Ok(Extent::new(description, bounds, heights, times))
    }

    pub(super) fn unit(&mut self, node: &WktNode, kind: UnitKind) -> Read<UnitOfMeasure> {
        // The exact value of a US survey foot, and how far others may differ.
        const US_FOOT: f64 = 12.0 / 39.37;
        const TOLERANCE: f64 = 1e-10;
        let too_few = || error(node, ParseErrorKind::NotEnoughChildren);
        let mut kind = kind;
        let mut name = node.children().first().ok_or_else(too_few)?.text();
        let factor = match node.children().get(1) {
            Some(factor) => number(factor)?,
            None if kind == UnitKind::Time => 0.0,
            None => return Err(too_few()),
        };
        let mut id = ("", "");
        if let Some(node) = node.child_of(&["ID", "AUTHORITY"]) {
            match node.children() {
                [code_space, code, ..] => id = (code_space.text(), code.text()),
                _ => self.warn(node, ParseErrorKind::NotEnoughChildren)?,
            }
        }
        if kind == UnitKind::Unknown {
            match name.to_ascii_lowercase().as_str() {
                "meter" | "metre" => {
                    kind = UnitKind::Linear;
                    name = "metre";
                    if id.0.is_empty() {
                        id = (Identifier::EPSG, "9001");
                    }
                }
                "degree" | "grad" => kind = UnitKind::Angular,
                _ => {}
            }
        }
        let factor = [UnitOfMeasure::DEGREE.conversion_to_si(), US_FOOT]
            .into_iter()
            .find(|exact| (factor - exact).abs() < TOLERANCE * factor)
            .unwrap_or(factor);
        Ok(UnitOfMeasure::new(name, factor, kind).with_id(id.0, id.1))
    }

    /// Reads the unit among the children, or returns [`UnitOfMeasure::NONE`].
    /// `kind` is the kind of a unit that does not tell its kind.
    pub(super) fn child_unit(&mut self, node: &WktNode, kind: UnitKind) -> Read<UnitOfMeasure> {
        let keywords = [
            ("LENGTHUNIT", UnitKind::Linear),
            ("ANGLEUNIT", UnitKind::Angular),
            ("SCALEUNIT", UnitKind::Scale),
            ("TIMEUNIT", UnitKind::Time),
            ("TEMPORALQUANTITY", UnitKind::Time),
            ("PARAMETRICUNIT", UnitKind::Parametric),
            ("UNIT", kind),
        ];
        for (keyword, kind) in keywords {
            if let Some(unit) = node.child(keyword) {
                return self.unit(unit, kind);
            }
        }
        Ok(UnitOfMeasure::NONE)
    }
}

/// The text of a child that must have exactly one value if it exists.
fn single_text<'a>(node: &'a WktNode, keyword: &str) -> Read<Option<&'a str>> {
    match node.child(keyword) {
        None => Ok(None),
        Some(child) => match child.children() {
            [text] => Ok(Some(text.text())),
            _ => Err(error(child, ParseErrorKind::WrongChildCount)),
        },
    }
}
