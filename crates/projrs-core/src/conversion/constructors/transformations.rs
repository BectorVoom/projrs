// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! Constructors for transformations with a known method.

use std::sync::Arc;

use super::super::transformation::{
    HELMERT_PARAMETERS, Space, helmert_space, known_method, known_parameter,
};
use super::super::{HelmertConvention, ParameterValue, Transformation, codes};
use crate::CoreError;
use crate::crs::Crs;
use crate::metadata::PositionalAccuracy;
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitOfMeasure};

/// The parameters of a Helmert transformation that changes with time.
///
/// Both lists hold three translations in metres, three rotations in arc seconds,
/// and the scale difference in parts per million.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeDependentHelmert {
    /// The values at the reference epoch.
    pub values: [f64; 7],
    /// The change of each value in a year.
    pub rates: [f64; 7],
    /// The reference epoch as a decimal year.
    pub reference_epoch: f64,
}

/// The parameters of the Molodensky methods.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MolodenskyParameters {
    /// The three translations in metres.
    pub translation: [f64; 3],
    /// The difference of the semi-major axes in metres.
    pub semi_major_axis_difference: f64,
    /// The difference of the flattenings.
    pub flattening_difference: f64,
}

/// The rates of the Helmert parameters, in the same order.
const RATES: [(i32, UnitOfMeasure); 7] = [
    (1040, UnitOfMeasure::METRE_PER_YEAR),
    (1041, UnitOfMeasure::METRE_PER_YEAR),
    (1042, UnitOfMeasure::METRE_PER_YEAR),
    (1043, UnitOfMeasure::ARC_SECOND_PER_YEAR),
    (1044, UnitOfMeasure::ARC_SECOND_PER_YEAR),
    (1045, UnitOfMeasure::ARC_SECOND_PER_YEAR),
    (1046, UnitOfMeasure::PPM_PER_YEAR),
];

impl Transformation {
    fn known(
        properties: ObjectProperties,
        [source, target]: [Arc<Crs>; 2],
        method: i32,
        values: impl IntoIterator<Item = (i32, Measure)>,
    ) -> Self {
        let values = values
            .into_iter()
            .filter_map(|(code, value)| known_parameter(code, ParameterValue::Measure(value)))
            .collect();
        Self::new(properties, source, target, known_method(method), values)
    }

    /// Creates a Helmert transformation that changes with time.
    ///
    /// # Errors
    /// Returns an error if `convention` has no rotations, or if the CRSs are not
    /// both geocentric, both geographic, or both spherical.
    pub fn time_dependent_helmert(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        convention: HelmertConvention,
        parameters: &TimeDependentHelmert,
    ) -> Result<Self, CoreError> {
        let first = match convention {
            HelmertConvention::PositionVector => {
                codes::METHOD_TIME_DEPENDENT_POSITION_VECTOR_GEOCENTRIC
            }
            HelmertConvention::CoordinateFrame => {
                codes::METHOD_TIME_DEPENDENT_COORDINATE_FRAME_GEOCENTRIC
            }
            HelmertConvention::Translation => {
                return Err(CoreError::InvalidOperation {
                    reason: "a time-dependent transformation needs a rotation convention",
                });
            }
        };
        let method = match helmert_space(&source, &target)? {
            Space::Geocentric => first,
            Space::Geographic2d => first + 1,
            Space::Geographic3d => first + 2,
        };
        let values = HELMERT_PARAMETERS.into_iter().zip(parameters.values);
        let rates = RATES.into_iter().zip(parameters.rates);
        let epoch = Measure::new(parameters.reference_epoch, UnitOfMeasure::YEAR);
        Ok(Self::known(
            properties,
            [source, target],
            method,
            values
                .chain(rates)
                .map(|((code, unit), value)| (code, Measure::new(value, unit)))
                .chain([(codes::PARAMETER_REFERENCE_EPOCH, epoch)]),
        ))
    }

    /// Creates a transformation with the Molodensky method.
    #[must_use]
    pub fn molodensky(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        parameters: &MolodenskyParameters,
    ) -> Self {
        let method = codes::METHOD_MOLODENSKY;
        Self::known(properties, [source, target], method, parameters.known())
    }

    /// Creates a transformation with the abridged Molodensky method.
    #[must_use]
    pub fn abridged_molodensky(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        parameters: &MolodenskyParameters,
    ) -> Self {
        let method = codes::METHOD_ABRIDGED_MOLODENSKY;
        Self::known(properties, [source, target], method, parameters.known())
    }

    /// Creates a transformation between heights with a grid in the VERTCON
    /// format.
    #[must_use]
    pub fn vertcon(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        file_name: impl Into<String>,
    ) -> Self {
        let file = known_parameter(
            codes::PARAMETER_VERTICAL_OFFSET_FILE,
            ParameterValue::FileName(file_name.into()),
        );
        let method = known_method(codes::METHOD_VERTCON);
        Self::new(
            properties,
            source,
            target,
            method,
            file.into_iter().collect(),
        )
    }

    /// Creates a change of the prime meridian. It is exact.
    #[must_use]
    pub fn longitude_rotation(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        offset: Measure,
    ) -> Self {
        Self::known(
            properties,
            [source, target],
            codes::METHOD_LONGITUDE_ROTATION,
            [(codes::PARAMETER_LONGITUDE_OFFSET, offset)],
        )
        .with_accuracy(PositionalAccuracy::new("0"))
    }

    /// Creates a shift of projected coordinates.
    #[must_use]
    pub fn cartesian_grid_offsets(
        properties: ObjectProperties,
        source: Arc<Crs>,
        target: Arc<Crs>,
        easting: Measure,
        northing: Measure,
    ) -> Self {
        Self::known(
            properties,
            [source, target],
            codes::METHOD_CARTESIAN_GRID_OFFSETS,
            [
                (codes::PARAMETER_EASTING_OFFSET, easting),
                (codes::PARAMETER_NORTHING_OFFSET, northing),
            ],
        )
    }
}

impl MolodenskyParameters {
    fn known(&self) -> [(i32, Measure); 5] {
        let metres = |value| Measure::new(value, UnitOfMeasure::METRE);
        let [x, y, z] = self.translation;
        [
            (codes::PARAMETER_X_AXIS_TRANSLATION, metres(x)),
            (codes::PARAMETER_Y_AXIS_TRANSLATION, metres(y)),
            (codes::PARAMETER_Z_AXIS_TRANSLATION, metres(z)),
            (
                codes::PARAMETER_SEMI_MAJOR_AXIS_DIFFERENCE,
                metres(self.semi_major_axis_difference),
            ),
            (
                codes::PARAMETER_FLATTENING_DIFFERENCE,
                Measure::new(self.flattening_difference, UnitOfMeasure::NONE),
            ),
        ]
    }
}
