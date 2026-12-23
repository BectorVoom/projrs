// Upstream: PROJ/src/iso19111/io.cpp

//! Reading any text that names or describes an object, as upstream's
//! `createFromUserInput` does.
//!
//! The text can be WKT, PROJJSON, a PROJ string, `AUTH:CODE`,
//! `AUTH:CODE+CODE`, an OGC URN or URL, `AUTO:`, the name of an object, two
//! names joined by ` + `, or one of these with ` @ epoch`.

mod codes;
mod error;
mod names;
mod urn;
mod wms;

use std::fmt;

pub use error::UserInputError;

use crate::catalog::{Catalog, NameCatalog};
use crate::conversion::{Conversion, CoordinateOperation, ProjBasedOperation, Transformation};
use crate::coordinate_metadata::CoordinateMetadata;
use crate::coordinate_system::{Axis, CoordinateSystem};
use crate::crs::Crs;
use crate::datum::{Datum, DatumEnsemble, EllipsoidDefinition, PrimeMeridian};
use crate::metadata::Identifier;
use crate::object::ObjectProperties;
use crate::parse_error::ParseErrorKind;
use crate::proj_string::ProjString;
use crate::proj_string::reader::ProjStringReader;
use crate::projjson::{ProjJsonObject, ProjJsonReader};
use crate::settings::Settings;
use crate::wkt::{WktObject, WktReader, starts_with_wkt_node};

/// What a text can describe.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // One object is read at a time.
pub enum UserObject {
    /// Coordinate metadata: a CRS with an epoch.
    CoordinateMetadata(CoordinateMetadata),
    /// A CRS.
    Crs(Crs),
    /// A datum.
    Datum(Datum),
    /// A datum ensemble.
    DatumEnsemble(DatumEnsemble),
    /// An ellipsoid.
    Ellipsoid(EllipsoidDefinition),
    /// A prime meridian.
    PrimeMeridian(PrimeMeridian),
    /// A coordinate system.
    CoordinateSystem(CoordinateSystem),
    /// An axis.
    Axis(Axis),
    /// A conversion.
    Conversion(Conversion),
    /// A transformation.
    Transformation(Transformation),
    /// Another coordinate operation: a concatenated one, a point motion, one
    /// that a PROJ string describes, or a conversion with its CRSs.
    Operation(CoordinateOperation),
    /// An identifier.
    Identifier(Identifier),
}

impl From<WktObject> for UserObject {
    fn from(object: WktObject) -> Self {
        match object {
            WktObject::CoordinateMetadata(metadata) => Self::CoordinateMetadata(metadata),
            WktObject::Crs(crs) => Self::Crs(crs),
            WktObject::Datum(datum) => Self::Datum(datum),
            WktObject::DatumEnsemble(ensemble) => Self::DatumEnsemble(ensemble),
            WktObject::Ellipsoid(ellipsoid) => Self::Ellipsoid(ellipsoid),
            WktObject::Conversion(conversion) => Self::Conversion(conversion),
            WktObject::InverseConversion(operation) => Self::Operation(operation),
            WktObject::Transformation(transformation) => Self::Transformation(transformation),
            WktObject::PointMotion(motion) => {
                Self::Operation(CoordinateOperation::PointMotion(motion))
            }
            WktObject::ConcatenatedOperation(chain) => {
                Self::Operation(CoordinateOperation::Concatenated(chain))
            }
            WktObject::ProjBased(operation) => {
                Self::Operation(CoordinateOperation::ProjBased(operation))
            }
            WktObject::Identifier(id) => Self::Identifier(id),
        }
    }
}

impl From<CoordinateOperation> for UserObject {
    fn from(operation: CoordinateOperation) -> Self {
        match operation {
            CoordinateOperation::Transformation(transformation) => {
                Self::Transformation(transformation)
            }
            CoordinateOperation::Conversion(ref conversion) if operation.source_crs().is_none() => {
                Self::Conversion(conversion.conversion().clone())
            }
            operation => Self::Operation(operation),
        }
    }
}

impl From<ProjJsonObject> for UserObject {
    fn from(object: ProjJsonObject) -> Self {
        match object {
            ProjJsonObject::CoordinateMetadata(metadata) => Self::CoordinateMetadata(metadata),
            ProjJsonObject::Crs(crs) => Self::Crs(crs),
            ProjJsonObject::Datum(datum) => Self::Datum(datum),
            ProjJsonObject::DatumEnsemble(ensemble) => Self::DatumEnsemble(ensemble),
            ProjJsonObject::Ellipsoid(ellipsoid) => Self::Ellipsoid(ellipsoid),
            ProjJsonObject::PrimeMeridian(meridian) => Self::PrimeMeridian(meridian),
            ProjJsonObject::CoordinateSystem(system) => Self::CoordinateSystem(system),
            ProjJsonObject::Axis(axis) => Self::Axis(axis),
            ProjJsonObject::Conversion(conversion) => Self::Conversion(conversion),
            ProjJsonObject::InverseConversion(operation) => Self::Operation(operation),
            ProjJsonObject::Transformation(transformation) => Self::Transformation(transformation),
            ProjJsonObject::PointMotion(motion) => {
                Self::Operation(CoordinateOperation::PointMotion(motion))
            }
            ProjJsonObject::ConcatenatedOperation(chain) => {
                Self::Operation(CoordinateOperation::Concatenated(chain))
            }
        }
    }
}

type Read<T = UserObject> = Result<T, UserInputError>;

/// Reads any text that names or describes an object.
#[derive(Clone, Copy, Default)]
pub struct UserInputReader<'a> {
    catalog: Option<&'a dyn NameCatalog>,
    settings: Option<&'a Settings>,
}

impl fmt::Debug for UserInputReader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserInputReader")
            .field("has_catalog", &self.catalog.is_some())
            .field("settings", &self.settings)
            .finish()
    }
}

impl<'a> UserInputReader<'a> {
    /// Creates a reader without a catalog and without settings. Codes, URNs,
    /// and names need a catalog.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            catalog: None,
            settings: None,
        }
    }

    /// Sets the catalog.
    #[must_use]
    pub const fn with_catalog(mut self, catalog: &'a dyn NameCatalog) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Sets the PROJ4 init rules and the search paths for init files.
    #[must_use]
    pub const fn with_settings(mut self, settings: &'a Settings) -> Self {
        self.settings = Some(settings);
        self
    }

    /// Reads an object.
    ///
    /// # Errors
    /// Returns an error if the text has no known form, if it names nothing that
    /// the catalog has, or if the catalog cannot be read.
    pub fn read(&self, text: &str) -> Result<UserObject, UserInputError> {
        let trimmed = text.trim_start_matches([' ', '\t', '\r', '\n']);
        let text = if trimmed.is_empty() { text } else { trimmed };
        // Such as `ITRF2014 @ 2025.0`.
        let Some((left, right)) = text.split_once('@') else {
            return self.read_without_epoch(text);
        };
        // The `@` may belong to a name.
        let failure = match self.read_without_epoch(text) {
            Err(failure) if !failure.is_database_failure() => failure,
            answer => return answer,
        };
        let right = right.trim_start_matches(' ');
        if right.is_empty() {
            return Err(failure);
        }
        let UserObject::Crs(crs) = self.read_without_epoch(left.trim_end_matches(' '))? else {
            return Err(failure);
        };
        let epoch = number(right).ok_or(UserInputError::BadEpoch)?;
        let takes_epoch = match self.catalog {
            Some(catalog) => catalog.takes_epoch(&crs)?,
            None => false,
        };
        let metadata =
            CoordinateMetadata::create_with_epoch_allowing_point_motion(crs, epoch, takes_epoch)?;
        Ok(UserObject::CoordinateMetadata(metadata))
    }

    fn read_without_epoch(&self, text: &str) -> Read {
        if text.starts_with('{') {
            let mut reader = ProjJsonReader::new();
            if let Some(catalog) = self.catalog {
                reader = reader.with_catalog(catalog);
            }
            return Ok(reader.read(text)?.value.into());
        }
        let is_step = ["step proj=", "step +proj="]
            .iter()
            .any(|start| starts_with_ignore_case(text, start));
        if !is_step && starts_with_wkt_node(text) {
            let mut reader = WktReader::new().with_strict(false);
            if let Some(catalog) = self.catalog {
                reader = reader.with_catalog(catalog);
            }
            return Ok(reader.read(text)?.value.into());
        }
        if is_proj_text(text) {
            let mut reader = ProjStringReader::new();
            if let Some(catalog) = self.catalog {
                reader = reader.with_catalog(catalog as &dyn Catalog);
            }
            if let Some(settings) = self.settings {
                reader = reader.with_settings(settings);
            }
            return match reader.read(text) {
                Ok(crs) => Ok(UserObject::Crs(crs.value)),
                Err(error) if error.kind() == ParseErrorKind::NeedsCatalogOrOperation => {
                    // An init file may give an operation.
                    let expanded = reader.expanded_init(text);
                    proj_operation(expanded.as_deref().unwrap_or(text)).ok_or_else(|| error.into())
                }
                Err(error) => Err(error.into()),
            };
        }
        if let Some(catalog) = self.catalog
            && let Some(rest) = urn::url_path(text)
        {
            return urn::from_url(catalog, text, rest).map(UserObject::Crs);
        }
        if starts_with_ignore_case(text, "AUTO:") {
            return wms::auto_crs(text.get(5..).unwrap_or_default()).map(UserObject::Crs);
        }
        let tokens: Vec<&str> = if text.contains(' ') {
            Vec::new()
        } else {
            text.split(':').collect()
        };
        if let [authority, code] = tokens[..] {
            let catalog = self.catalog.ok_or(UserInputError::NoCatalog)?;
            return codes::from_code(catalog, authority, code).map(UserObject::Crs);
        }
        // Such as `ESRI:103668+EPSG:5703`.
        if let [first, middle, last] = tokens[..]
            && let Some((code, second)) = middle.split_once('+')
            && !second.contains('+')
        {
            let catalog = self.catalog.ok_or(UserInputError::NoCatalog)?;
            return codes::compound(catalog, (first, code), (second, last)).map(UserObject::Crs);
        }
        if text.starts_with("urn:ogc:def:crs,") {
            return urn::combined_crs(self.catalog.ok_or(UserInputError::NoCatalog)?, text);
        }
        if text.starts_with("urn:ogc:def:coordinateOperation,") {
            return urn::concatenated(self.catalog.ok_or(UserInputError::NoCatalog)?, text);
        }
        if let Some(object) = urn::single(self.catalog, text, &tokens)? {
            return Ok(object);
        }
        match self.catalog {
            Some(catalog) => names::search(catalog, text),
            None => Err(UserInputError::Unrecognized),
        }
    }
}

fn starts_with_ignore_case(text: &str, start: &str) -> bool {
    text.get(..start.len())
        .is_some_and(|found| found.eq_ignore_ascii_case(start))
}

/// The operation of a PROJ string that describes no CRS. Whether its parameters
/// make sense is not known here, because this crate has no operations.
///
/// Upstream: the end of `createFromPROJString`.
fn proj_operation(text: &str) -> Option<UserObject> {
    let string = ProjString::parse(text).ok()?;
    // One step with `+init` stands for a CRS that could not be found.
    if matches!(string.steps.as_slice(), [step] if step.is_init) {
        return None;
    }
    let properties = ObjectProperties::new(string.title);
    let operation = ProjBasedOperation::without_crs(properties, text).ok()?;
    Some(UserObject::Operation(CoordinateOperation::ProjBased(
        operation,
    )))
}

fn is_proj_text(text: &str) -> bool {
    let unprefixed = text.strip_prefix('+').unwrap_or(text);
    ["proj=", "init=", "title="]
        .iter()
        .any(|start| unprefixed.starts_with(start))
        || [" +proj=", " proj=", " +init=", " init="]
            .iter()
            .any(|part| text.contains(part))
}

/// A whole text as a number.
fn number(text: &str) -> Option<f64> {
    text.trim_start().parse().ok()
}
