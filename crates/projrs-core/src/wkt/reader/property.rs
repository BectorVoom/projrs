// Upstream: PROJ/src/iso19111/io.cpp

//! Reads names, identifiers, uses, and units.

use super::{Read, State, checked, child_text, error, number};
use crate::ParseErrorKind;
use crate::catalog::ObjectKind;
use crate::catalog::lookup::Lookup;
use crate::conversion::southern_utm_code;
use crate::metadata::{
    Citation, Extent, GeographicBoundingBox, Identifier, TemporalExtent, VerticalExtent,
};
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
pub(super) fn identifier(
    parent: Option<&WktNode>,
    node: &WktNode,
    lookup: Option<&Lookup<'_>>,
) -> Option<Identifier> {
    let [code_space, code, rest @ ..] = node.children() else {
        return None;
    };
    let mut code_space = code_space.text().to_owned();
    let mut version = rest
        .first()
        .filter(|node| node.children().is_empty())
        .map(WktNode::text)
        .filter(|version| !version.is_empty());
    // Such as IAU with 2015, which is IAU_2015.
    if let Some(text) = version
        && let Some(lookup) = lookup
        && let Some(Some(versioned)) =
            lookup.get(lookup.catalog().versioned_authority(&code_space, text))
    {
        code_space = versioned;
        version = None;
    }
    let code = parent
        .filter(|parent| parent.value() == "CONVERSION" && code_space == Identifier::EPSG)
        .and_then(|parent| southern_utm_code(parent.children().first()?.text()))
        .unwrap_or_else(|| code.text().to_owned());
    let mut id = Identifier::new(code_space, code);
    if let Some(version) = version {
        id = id.with_version(version);
    }
    if let Some(title) = child_text(node, "CITATION") {
        id = id.with_authority(Citation::new(title));
    }
    if let Some(uri) = child_text(node, "URI") {
        id = id.with_uri(uri);
    }
    Some(id)
}

impl State<'_> {
    /// Reads the name, identifiers, remarks, and uses of a node.
    pub(super) fn details(&mut self, node: &WktNode) -> Read<Details> {
        let mut ids = Vec::new();
        for child in node.children() {
            if child.is_one_of(&["ID", "AUTHORITY"]) {
                match identifier(Some(node), child, self.lookup) {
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
            let mut alias_of = None;
            if node.is_one_of(&["GEOGCS"]) && name.starts_with("GCS_") {
                self.is_esri = true;
                match name {
                    "GCS_WGS_1984" => name = "WGS 84",
                    "GCS_unknown" => name = "unknown",
                    _ => alias_of = Some(ObjectKind::GeodeticCrs),
                }
            } else if self.is_esri && node.is_one_of(&["SPHEROID"]) {
                if name == "WGS_1984" {
                    name = "WGS 84";
                    if ids.is_empty() {
                        ids.push(Identifier::new(Identifier::EPSG, 7030));
                    }
                } else {
                    alias_of = Some(ObjectKind::Ellipsoid);
                }
            }
            properties = match alias_of.and_then(|kind| Some((kind, self.official(name, kind)?))) {
                // No identifier for a CRS, whose axis order may differ.
                Some((ObjectKind::GeodeticCrs, (official, _))) => properties.with_name(official),
                Some((_, (official, id))) => {
                    if ids.is_empty() {
                        ids.push(id);
                    }
                    properties.with_name(official)
                }
                None => properties.with_name(name),
            };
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
        let mut name = node
            .children()
            .first()
            .ok_or_else(too_few)?
            .text()
            .to_owned();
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
        let mut asks_catalog = true;
        if kind == UnitKind::Unknown {
            match name.to_ascii_lowercase().as_str() {
                "meter" | "metre" => {
                    kind = UnitKind::Linear;
                    "metre".clone_into(&mut name);
                    if id.0.is_empty() {
                        id = (Identifier::EPSG, "9001");
                        asks_catalog = false;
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
        let esri = (self.is_esri && asks_catalog)
            .then(|| self.official(&name, ObjectKind::UnitOfMeasure))
            .flatten();
        Ok(match esri {
            Some((name, id)) => UnitOfMeasure::new(name, factor, kind)
                .with_id(id.code_space().unwrap_or_default(), id.code()),
            None => UnitOfMeasure::new(name, factor, kind).with_id(id.0, id.1),
        })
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
