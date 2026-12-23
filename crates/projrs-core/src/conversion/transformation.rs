// Upstream: PROJ/src/iso19111/operation/transformation.cpp

use std::sync::Arc;

use super::epochs::Epochs;
use super::mapping::starts_with_ignore_case;
use super::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    codes, parameter_name,
};
use crate::CoreError;
use crate::crs::{Crs, CrsSource, GeodeticCrs, transformation_source};
use crate::metadata::PositionalAccuracy;
use crate::object::{Criterion, ObjectDomain, ObjectProperties};
use crate::unit::{Measure, UnitOfMeasure};

/// Upstream's name for the method that adds the height of the geoid.
const HEIGHT_TO_GEOGRAPHIC_3D: &str = "GravityRelatedHeight to Geographic3D";

/// EPSG codes of the methods from a height above the ellipsoid to another height
/// or depth.
const GEOGRAPHIC_3D_TO_HEIGHT_CODES: [&str; 42] = [
    "1025", "1030", "1045", "1047", "1048", "1050", "1059", "1088", "1060", "1072", "1073", "1081",
    "1083", "1089", "1090", "1091", "1092", "1093", "1094", "1095", "1096", "1097", "1098", "1100",
    "1103", "1105", "1109", "1110", "1115", "1118", "1122", "1124", "1126", "1127", "1128", "1135",
    "9661", "9662", "9663", "9664", "9665", "9635",
];

/// Returns whether a method changes a height above the ellipsoid to another one.
pub(crate) fn is_geographic_3d_to_height(method: &OperationMethod, allows_inverse: bool) -> bool {
    const NAME: &str = "Geographic3D to GravityRelatedHeight";
    let properties = method.properties();
    let name = properties.name();
    starts_with_ignore_case(name, NAME)
        || allows_inverse && starts_with_ignore_case(name, &format!("Inverse of {NAME}"))
        || properties.identifiers().iter().any(|id| {
            let space = id.code_space().unwrap_or("");
            (space.eq_ignore_ascii_case("EPSG")
                || allows_inverse && space.eq_ignore_ascii_case("INVERSE(EPSG)"))
                && GEOGRAPHIC_3D_TO_HEIGHT_CODES.contains(&id.code())
        })
}

/// The sign of the rotations in a Helmert transformation.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HelmertConvention {
    /// There are no rotations and no scale.
    Translation,
    /// The rotations turn the position of a point.
    PositionVector,
    /// The rotations turn the axes.
    CoordinateFrame,
}

impl HelmertConvention {
    /// The EPSG codes for geocentric, geographic 2D, and geographic 3D CRSs.
    const fn method_codes(self) -> [i32; 3] {
        match self {
            Self::Translation => [
                codes::METHOD_GEOCENTRIC_TRANSLATION_GEOCENTRIC,
                codes::METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_2D,
                codes::METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_3D,
            ],
            Self::PositionVector => [
                codes::METHOD_POSITION_VECTOR_GEOCENTRIC,
                codes::METHOD_POSITION_VECTOR_GEOGRAPHIC_2D,
                codes::METHOD_POSITION_VECTOR_GEOGRAPHIC_3D,
            ],
            Self::CoordinateFrame => [
                codes::METHOD_COORDINATE_FRAME_GEOCENTRIC,
                codes::METHOD_COORDINATE_FRAME_GEOGRAPHIC_2D,
                codes::METHOD_COORDINATE_FRAME_GEOGRAPHIC_3D,
            ],
        }
    }
}

/// A change from one datum to another.
#[derive(Clone, Debug)]
pub struct Transformation {
    operation: Conversion,
    source: Arc<Crs>,
    target: Arc<Crs>,
    interpolation: Option<Arc<Crs>>,
    accuracies: Vec<PositionalAccuracy>,
    version: Option<String>,
    ballpark: bool,
    epochs: Epochs,
    /// The operation that this one is the inverse of.
    forward: Option<Box<Self>>,
}

/// The forward operation only matters for the next inversion, so it is not
/// compared.
impl PartialEq for Transformation {
    fn eq(&self, other: &Self) -> bool {
        self.operation == other.operation
            && self.source == other.source
            && self.target == other.target
            && self.interpolation == other.interpolation
            && self.accuracies == other.accuracies
            && self.version == other.version
            && self.ballpark == other.ballpark
            && self.epochs == other.epochs
    }
}

impl Transformation {
    /// Creates a transformation with any method and parameters.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        method: OperationMethod,
        values: Vec<OperationParameterValue>,
    ) -> Self {
        // Upstream marks a transformation by its name.
        let ballpark = contains_ignore_case(properties.name(), "ballpark");
        Self {
            ballpark,
            operation: Conversion::new(properties, method, values),
            source,
            target,
            interpolation: None,
            accuracies: Vec::new(),
            version: None,
            epochs: Epochs::default(),
            forward: None,
        }
    }

    /// The operation that this one is the inverse of, with all that the
    /// inverse does not keep, such as the accuracy of a longitude rotation.
    pub(super) fn forward(&self) -> Option<&Self> {
        self.forward.as_deref()
    }

    pub(super) fn set_forward(&mut self, forward: Self) {
        self.forward = Some(Box::new(forward));
    }

    pub(super) fn set_interpolation_crs(&mut self, crs: Arc<Crs>) {
        self.interpolation = Some(crs);
    }

    pub(super) const fn properties_mut(&mut self) -> &mut ObjectProperties {
        &mut self.operation.properties
    }

    pub(super) const fn ballpark(&self) -> bool {
        self.ballpark
    }

    pub(crate) const fn epochs(&self) -> Epochs {
        self.epochs
    }

    pub(super) const fn set_epochs(&mut self, epochs: Epochs) {
        self.epochs = epochs;
    }

    pub(super) const fn set_ballpark(&mut self, ballpark: bool) {
        self.ballpark = ballpark;
    }

    /// Creates the transformation of a bound CRS, whose text does not give the
    /// source CRS.
    pub(crate) fn to_hub(
        properties: ObjectProperties,
        base: &Crs,
        hub: Arc<Crs>,
        method: OperationMethod,
        values: Vec<OperationParameterValue>,
    ) -> Result<Self, CoreError> {
        let source = Arc::new(transformation_source(base, &hub)?);
        let transformation = Self::new(properties, source, hub, method, values);
        Ok(transformation
            .with_height_to_ellipsoid()
            .unwrap_or(transformation))
    }

    /// Creates a Helmert transformation.
    ///
    /// `parameters` holds three translations in metres, three rotations in arc
    /// seconds, and the scale difference in parts per million.
    /// [`HelmertConvention::Translation`] uses only the first three.
    ///
    /// # Errors
    /// Returns an error if the CRSs are not both geocentric, both geographic, or
    /// both spherical.
    pub fn helmert(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        convention: HelmertConvention,
        parameters: &[f64; 7],
    ) -> Result<Self, CoreError> {
        let [geocentric, geographic_2d, geographic_3d] = convention.method_codes();
        let code = match helmert_space(&source, &target)? {
            Space::Geocentric => geocentric,
            Space::Geographic2d => geographic_2d,
            Space::Geographic3d => geographic_3d,
        };
        let count = match convention {
            HelmertConvention::Translation => 3,
            _ => 7,
        };
        let values = HELMERT_PARAMETERS
            .iter()
            .zip(parameters)
            .take(count)
            .filter_map(|((code, unit), value)| {
                known_parameter(
                    *code,
                    ParameterValue::Measure(Measure::new(*value, unit.clone())),
                )
            })
            .collect();
        let method = known_method(code);
        Ok(Self::new(properties, source, target, method, values))
    }

    /// Creates the transformation to WGS 84 from the values of `TOWGS84` in
    /// WKT 1. There are 3 or 7 values.
    ///
    /// # Errors
    /// Returns an error if the number of values is wrong, or if `source`
    /// contains no geodetic CRS.
    pub fn from_towgs84(source: &Crs, parameters: &[f64]) -> Result<Self, CoreError> {
        let (convention, parameters) = match *parameters {
            [x, y, z] => (
                HelmertConvention::Translation,
                [x, y, z, 0.0, 0.0, 0.0, 0.0],
            ),
            [x, y, z, rx, ry, rz, scale] => (
                HelmertConvention::PositionVector,
                [x, y, z, rx, ry, rz, scale],
            ),
            _ => {
                return Err(CoreError::WrongParameterCount {
                    expected: 7,
                    actual: parameters.len(),
                });
            }
        };
        let geodetic = source
            .geodetic_crs()
            .ok_or(CoreError::NoGeodeticCrs { crs: source.kind() })?;
        let name = format!(
            "Transformation from {} to WGS84",
            geodetic.properties().name()
        );
        let target = if geodetic.is_geographic() || geodetic.is_spherical_planetocentric() {
            GeodeticCrs::epsg_4326()
        } else {
            GeodeticCrs::epsg_4978()
        };
        Self::helmert(
            ObjectProperties::new(name),
            Arc::new(geodetic.clone().into()),
            Arc::new(target.into()),
            convention,
            &parameters,
        )
    }

    /// Creates a transformation that uses a grid in the `NTv2` format.
    #[must_use]
    pub fn ntv2(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        file_name: impl Into<String>,
    ) -> Self {
        let file = known_parameter(
            codes::PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE,
            ParameterValue::FileName(file_name.into()),
        );
        Self::new(
            properties,
            source,
            target,
            known_method(codes::METHOD_NTV2),
            file.into_iter().collect(),
        )
    }

    /// Sets the CRS in which a grid is read.
    #[must_use]
    pub fn with_interpolation_crs(mut self, crs: Arc<Crs>) -> Self {
        self.interpolation = Some(crs);
        self
    }

    /// Sets the epochs of the source and target coordinates, as decimal years.
    #[must_use]
    pub(crate) fn with_epochs(mut self, epochs: Epochs) -> Self {
        self.epochs = epochs;
        self
    }

    /// Adds an accuracy.
    #[must_use]
    pub fn with_accuracy(mut self, accuracy: PositionalAccuracy) -> Self {
        self.accuracies.push(accuracy);
        self
    }

    /// Sets the version of the operation.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Adds a use of the transformation.
    #[must_use]
    pub fn with_domain(mut self, domain: ObjectDomain) -> Self {
        self.operation = self.operation.with_domain(domain);
        self
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        self.operation.properties()
    }

    /// What the transformation is used for, and where.
    #[must_use]
    pub fn domains(&self) -> &[ObjectDomain] {
        self.operation.domains()
    }

    /// The method.
    #[must_use]
    pub const fn method(&self) -> &OperationMethod {
        self.operation.method()
    }

    /// The parameters and their values, in order.
    #[must_use]
    pub fn values(&self) -> &[OperationParameterValue] {
        self.operation.values()
    }

    /// The value of the parameter with an EPSG code.
    #[must_use]
    pub fn value(&self, code: i32) -> Option<&ParameterValue> {
        self.operation.value(code)
    }

    /// The conversion of the parameters.
    #[must_use]
    pub(crate) const fn operation(&self) -> &Conversion {
        &self.operation
    }

    /// The CRS of the input.
    #[must_use]
    pub const fn source_crs(&self) -> &Arc<Crs> {
        &self.source
    }

    /// Replaces the two CRSs.
    pub(super) fn set_crs(&mut self, source: Arc<Crs>, target: Arc<Crs>) {
        if let Some(forward) = &mut self.forward {
            forward.source = Arc::clone(&target);
            forward.target = Arc::clone(&source);
        }
        self.source = source;
        self.target = target;
    }

    /// The CRS of the output.
    #[must_use]
    pub const fn target_crs(&self) -> &Arc<Crs> {
        &self.target
    }

    /// The CRS in which a grid is read.
    #[must_use]
    pub const fn interpolation_crs(&self) -> Option<&Arc<Crs>> {
        self.interpolation.as_ref()
    }

    /// The accuracies.
    #[must_use]
    pub fn accuracies(&self) -> &[PositionalAccuracy] {
        &self.accuracies
    }

    /// The version of the operation.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The horizontal grids, if PROJ strings can name them with `nadgrids`.
    #[must_use]
    pub fn nadgrids(&self) -> Option<&str> {
        let file = |code| self.file_name(code).filter(|name| !name.is_empty());
        let name = self.method().properties().name();
        if self.method().epsg_code() == Some(codes::METHOD_NADCON) {
            return file(codes::PARAMETER_LONGITUDE_DIFFERENCE_FILE)
                .and_then(|_| file(codes::PARAMETER_LATITUDE_DIFFERENCE_FILE));
        }
        if self.method().epsg_code() == Some(codes::METHOD_NTV2)
            || name.eq_ignore_ascii_case("HORIZONTAL_SHIFT_GTIFF")
        {
            return file(codes::PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE);
        }
        None
    }

    /// The grid with the height of the geoid, if the method is a transformation
    /// between heights above the geoid and above the ellipsoid.
    #[must_use]
    pub fn geoid_grids(&self) -> Option<&str> {
        let is_height_to_ellipsoid = self
            .method()
            .properties()
            .name()
            .eq_ignore_ascii_case(HEIGHT_TO_GEOGRAPHIC_3D);
        if !is_height_to_ellipsoid && !is_geographic_3d_to_height(self.method(), false) {
            return None;
        }
        self.file_name(codes::PARAMETER_GEOID_CORRECTION_FILENAME)
            .filter(|name| !name.is_empty())
    }

    /// The file of the parameter with an EPSG code, or with the name that belongs
    /// to the code.
    fn file_name(&self, code: i32) -> Option<&str> {
        let by_name = || self.operation.value_by_name(parameter_name(code)?);
        match self.value(code).or_else(by_name) {
            Some(ParameterValue::FileName(name)) => Some(name),
            _ => None,
        }
    }

    /// Creates the transformation from heights above the geoid to heights above
    /// the ellipsoid with a grid.
    #[must_use]
    pub fn height_to_geographic_3d(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        file_name: impl Into<String>,
    ) -> Self {
        let file = known_parameter(
            codes::PARAMETER_GEOID_CORRECTION_FILENAME,
            ParameterValue::FileName(file_name.into()),
        );
        Self::new(
            properties,
            source,
            target,
            OperationMethod::new(ObjectProperties::new(HEIGHT_TO_GEOGRAPHIC_3D)),
            file.into_iter().collect(),
        )
    }

    /// The transformation in the direction from a height to the ellipsoid, if it
    /// was written in the other direction.
    fn with_height_to_ellipsoid(&self) -> Option<Self> {
        let is_suitable = matches!(*self.source, Crs::Vertical(_))
            && matches!(&*self.target, Crs::Geodetic(crs) if crs.is_geographic())
            && is_geographic_3d_to_height(self.method(), true);
        match self.file_name(codes::PARAMETER_GEOID_CORRECTION_FILENAME) {
            Some(file) if is_suitable => {
                let mut result = Self::height_to_geographic_3d(
                    self.properties().clone(),
                    Arc::clone(&self.source),
                    Arc::clone(&self.target),
                    file,
                );
                result.interpolation.clone_from(&self.interpolation);
                Some(result)
            }
            _ => None,
        }
    }

    /// The parameters as `TOWGS84` in WKT 1: translations in metres, rotations of
    /// the position vector in arc seconds, and the scale difference in parts per
    /// million. `None` if the method does not fit.
    #[must_use]
    pub fn towgs84_parameters(&self) -> Option<[f64; 7]> {
        self.operation.towgs84_parameters()
    }

    /// Compares the methods and parameters, but not the two CRSs.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        let ellipsoid = |crs: &Self| match &*crs.source {
            Crs::Geodetic(crs) => Some(crs.ellipsoid().clone()),
            _ => None,
        };
        self.operation.is_equivalent_on(
            ellipsoid(self).as_ref(),
            &other.operation,
            ellipsoid(other).as_ref(),
            criterion,
        )
    }

    /// Returns the transformation between the 3D forms of both CRSs.
    pub(crate) fn promote_to_3d(&self, source: Option<&dyn CrsSource>) -> Result<Self, CoreError> {
        self.map_crs(|crs| crs.promote_to_3d(None, source))
    }

    /// Returns the transformation between the 2D forms of both CRSs.
    pub(crate) fn demote_to_2d(&self, source: Option<&dyn CrsSource>) -> Result<Self, CoreError> {
        self.map_crs(|crs| crs.demote_to_2d(None, source))
    }

    fn map_crs(&self, change: impl Fn(&Crs) -> Result<Crs, CoreError>) -> Result<Self, CoreError> {
        Ok(Self {
            source: Arc::new(change(&self.source)?),
            target: Arc::new(change(&self.target)?),
            ..self.clone()
        })
    }
}

pub(super) const HELMERT_PARAMETERS: [(i32, UnitOfMeasure); 7] = [
    (codes::PARAMETER_X_AXIS_TRANSLATION, UnitOfMeasure::METRE),
    (codes::PARAMETER_Y_AXIS_TRANSLATION, UnitOfMeasure::METRE),
    (codes::PARAMETER_Z_AXIS_TRANSLATION, UnitOfMeasure::METRE),
    (codes::PARAMETER_X_AXIS_ROTATION, UnitOfMeasure::ARC_SECOND),
    (codes::PARAMETER_Y_AXIS_ROTATION, UnitOfMeasure::ARC_SECOND),
    (codes::PARAMETER_Z_AXIS_ROTATION, UnitOfMeasure::ARC_SECOND),
    (
        codes::PARAMETER_SCALE_DIFFERENCE,
        UnitOfMeasure::PARTS_PER_MILLION,
    ),
];

impl Conversion {
    pub(super) fn towgs84_parameters(&self) -> Option<[f64; 7]> {
        let name = self.method().properties().name();
        let code = self.method().epsg_code();
        let count = self.values().len();
        let (needed, sign) = if count == 7 && contains_ignore_case(name, "Coordinate Frame")
            || matches!(
                code,
                Some(
                    codes::METHOD_COORDINATE_FRAME_GEOCENTRIC
                        | codes::METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOCENTRIC
                        | codes::METHOD_COORDINATE_FRAME_GEOGRAPHIC_2D
                        | codes::METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOGRAPHIC_2D
                        | codes::METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOGRAPHIC_3D
                        | codes::METHOD_COORDINATE_FRAME_GEOGRAPHIC_3D
                        | codes::METHOD_COORDINATE_FRAME_GEOG3D_TO_COMPOUND
                )
            ) {
            (7, -1.0)
        } else if count == 7 && contains_ignore_case(name, "Position Vector")
            || matches!(
                code,
                Some(
                    codes::METHOD_POSITION_VECTOR_GEOCENTRIC
                        | codes::METHOD_POSITION_VECTOR_GEOGRAPHIC_2D
                        | codes::METHOD_POSITION_VECTOR_GEOGRAPHIC_3D
                )
            )
        {
            (7, 1.0)
        } else if count == 3 && contains_ignore_case(name, "Geocentric translations")
            || matches!(
                code,
                Some(
                    codes::METHOD_GEOCENTRIC_TRANSLATION_GEOCENTRIC
                        | codes::METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_2D
                        | codes::METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_3D
                )
            )
        {
            (3, 1.0)
        } else {
            return None;
        };

        let mut result = [0.0; 7];
        for (index, (slot, (code, unit))) in result.iter_mut().zip(&HELMERT_PARAMETERS).enumerate()
        {
            let Some(measure) = self.measure(*code) else {
                if index < needed {
                    return None;
                }
                continue;
            };
            let is_rotation = (3..6).contains(&index);
            let value = measure.convert_to(unit) * if is_rotation { sign } else { 1.0 };
            // Avoids a negative zero, which would be written as `-0`.
            *slot = if value == 0.0 { 0.0 } else { value };
        }
        Some(result)
    }
}

fn contains_ignore_case(text: &str, part: &str) -> bool {
    text.to_ascii_lowercase()
        .contains(&part.to_ascii_lowercase())
}

pub(super) fn known_method(code: i32) -> OperationMethod {
    OperationMethod::from_code(code)
        .unwrap_or_else(|| OperationMethod::new(ObjectProperties::default()))
}

pub(super) fn known_parameter(code: i32, value: ParameterValue) -> Option<OperationParameterValue> {
    Some(OperationParameterValue {
        parameter: OperationParameter::from_code(code)?,
        value,
    })
}

pub(super) enum Space {
    Geocentric,
    Geographic2d,
    Geographic3d,
}

pub(super) fn helmert_space(source: &Crs, target: &Crs) -> Result<Space, CoreError> {
    let error = CoreError::UnsuitableTransformation {
        source_crs: source.kind(),
        target_crs: target.kind(),
    };
    let (Crs::Geodetic(source), Crs::Geodetic(target)) = (source, target) else {
        return Err(error);
    };
    if source.is_geocentric() && target.is_geocentric() {
        return Ok(Space::Geocentric);
    }
    let has_angles = |crs: &GeodeticCrs| crs.is_geographic() || crs.is_spherical_planetocentric();
    if !has_angles(source) || !has_angles(target) {
        return Err(error);
    }
    let has_two_axes = |crs: &GeodeticCrs| crs.coordinate_system().axes().len() == 2;
    Ok(if has_two_axes(source) && has_two_axes(target) {
        Space::Geographic2d
    } else {
        Space::Geographic3d
    })
}
