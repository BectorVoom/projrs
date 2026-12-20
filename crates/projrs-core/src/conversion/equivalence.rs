// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Finds out whether two conversions give the same coordinates.

use super::{Conversion, OperationParameterValue, codes};
use crate::datum::EllipsoidDefinition;
use crate::object::Criterion;
use crate::unit::UnitKind;

/// A conversion, and the ellipsoid that its input coordinates refer to.
#[derive(Clone, Copy)]
struct Located<'a> {
    conversion: &'a Conversion,
    ellipsoid: Option<&'a EllipsoidDefinition>,
}

impl Conversion {
    /// Compares two conversions.
    ///
    /// Some pairs of methods are equivalent only on certain ellipsoids. Use
    /// [`Self::is_equivalent_on`] if the ellipsoids are known.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.is_equivalent_on(None, other, None, criterion)
    }

    /// Compares two conversions that are used on given ellipsoids.
    ///
    /// Unless the criterion is [`Criterion::Strict`], this also recognizes the
    /// same conversion in another form, such as the Lambert conformal conic with
    /// one and with two standard parallels.
    #[must_use]
    pub fn is_equivalent_on(
        &self,
        ellipsoid: Option<&EllipsoidDefinition>,
        other: &Self,
        other_ellipsoid: Option<&EllipsoidDefinition>,
        criterion: Criterion,
    ) -> bool {
        let this = Located {
            conversion: self,
            ellipsoid,
        };
        let other = Located {
            conversion: other,
            ellipsoid: other_ellipsoid,
        };
        if criterion == Criterion::Strict {
            return is_strictly_equal(self, other.conversion);
        }
        is_equivalent(this, other, criterion, Direction::First)
    }

    fn is_same_method(&self, other: &Self, criterion: Criterion) -> bool {
        if !self
            .method
            .properties()
            .is_equivalent_to(other.method.properties(), criterion)
            || self.values.len() != other.values.len()
        {
            return false;
        }
        let mut candidates: Vec<_> = other.values.iter().collect();
        self.values.iter().all(|entry| {
            let position = candidates.iter().position(|candidate| {
                entry
                    .parameter
                    .is_equivalent_to(&candidate.parameter, criterion)
            });
            position
                .map(|position| candidates.remove(position))
                .is_some()
        })
    }
}

fn is_strictly_equal(a: &Conversion, b: &Conversion) -> bool {
    let criterion = Criterion::Strict;
    a.properties.is_equivalent_to(&b.properties, criterion)
        && a.method
            .properties()
            .is_equivalent_to(b.method.properties(), criterion)
        && a.values.len() == b.values.len()
        && a.values
            .iter()
            .zip(&b.values)
            .all(|(a, b)| a.is_equivalent_to(b, criterion))
}

/// Whether the two conversions were already swapped once.
#[derive(Clone, Copy, PartialEq)]
enum Direction {
    First,
    Second,
}

fn is_equivalent(
    this: Located<'_>,
    other: Located<'_>,
    criterion: Criterion,
    direction: Direction,
) -> bool {
    let code = this.conversion.method.epsg_code();
    let other_code = other.conversion.method.epsg_code();
    let is_same_method = criterion == Criterion::Equivalent && code.is_some() && code == other_code
        || this.conversion.is_same_method(other.conversion, criterion);
    if is_same_method || criterion == Criterion::Equivalent && is_spherical_variant(this, other) {
        return has_equivalent_values(this, other, criterion, direction);
    }
    if criterion != Criterion::Equivalent {
        return false;
    }
    if let (Some(code), Some(other_code)) = (code, other_code) {
        if is_helmert(code) && is_helmert(other_code) {
            return has_equivalent_towgs84(this.conversion, other.conversion);
        }
        return is_equivalent_in_other_form(this, code, other, other_code, criterion);
    }
    false
}

/// On a sphere, the method for ellipsoids and the one for spheres agree.
fn is_spherical_variant(this: Located<'_>, other: Located<'_>) -> bool {
    const PAIRS: [(i32, i32); 3] = [
        (
            codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA,
            codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA_SPHERICAL,
        ),
        (
            codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA,
            codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA_SPHERICAL,
        ),
        (
            codes::METHOD_EQUIDISTANT_CYLINDRICAL,
            codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL,
        ),
    ];
    let (Some(a), Some(b)) = (
        this.conversion.method.epsg_code(),
        other.conversion.method.epsg_code(),
    ) else {
        return false;
    };
    let is_sphere = |ellipsoid: Option<&EllipsoidDefinition>| {
        ellipsoid.is_some_and(EllipsoidDefinition::is_sphere)
    };
    (PAIRS.contains(&(a, b)) || PAIRS.contains(&(b, a)))
        && is_sphere(this.ellipsoid)
        && is_sphere(other.ellipsoid)
}

/// Methods whose parameters fit into `TOWGS84` of WKT 1.
fn is_helmert(code: i32) -> bool {
    matches!(
        code,
        codes::METHOD_GEOCENTRIC_TRANSLATION_GEOCENTRIC
            | codes::METHOD_POSITION_VECTOR_GEOCENTRIC
            | codes::METHOD_COORDINATE_FRAME_GEOCENTRIC
            | codes::METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_2D
            | codes::METHOD_POSITION_VECTOR_GEOGRAPHIC_2D
            | codes::METHOD_COORDINATE_FRAME_GEOGRAPHIC_2D
            | codes::METHOD_GEOCENTRIC_TRANSLATION_GEOGRAPHIC_3D
            | codes::METHOD_POSITION_VECTOR_GEOGRAPHIC_3D
            | codes::METHOD_COORDINATE_FRAME_GEOGRAPHIC_3D
            | codes::METHOD_COORDINATE_FRAME_GEOG3D_TO_COMPOUND
    )
}

fn has_equivalent_towgs84(this: &Conversion, other: &Conversion) -> bool {
    match (this.towgs84_parameters(), other.towgs84_parameters()) {
        (Some(a), Some(b)) => a
            .iter()
            .zip(&b)
            .all(|(a, b)| (a - b).abs() <= 1e-10 * a.abs()),
        _ => false,
    }
}

/// Converts between methods with one and two standard parallels.
fn is_equivalent_in_other_form(
    this: Located<'_>,
    code: i32,
    other: Located<'_>,
    other_code: i32,
    criterion: Criterion,
) -> bool {
    use codes::{
        METHOD_LAMBERT_CONIC_CONFORMAL_1SP as CONIC_1SP,
        METHOD_LAMBERT_CONIC_CONFORMAL_2SP as CONIC_2SP, METHOD_MERCATOR_VARIANT_A as MERCATOR_A,
        METHOD_MERCATOR_VARIANT_B as MERCATOR_B,
    };
    match (code, other_code) {
        // Two parallels have more freedom, so always convert them to one.
        (CONIC_1SP, CONIC_2SP) => is_equivalent(other, this, criterion, Direction::First),
        (MERCATOR_A, MERCATOR_B) | (MERCATOR_B, MERCATOR_A) | (CONIC_2SP, CONIC_1SP) => {
            this.to_method(other_code).is_some_and(|converted| {
                let converted = Located {
                    conversion: &converted,
                    ellipsoid: this.ellipsoid,
                };
                is_equivalent(converted, other, criterion, Direction::First)
            })
        }
        _ => false,
    }
}

impl Located<'_> {
    fn to_method(self, code: i32) -> Option<Conversion> {
        self.conversion.to_method(code, self.ellipsoid?)
    }
}

/// What comparing one parameter with those of the other conversion found.
enum Match {
    Equivalent,
    OtherValue,
    Missing,
}

fn has_equivalent_values(
    this: Located<'_>,
    other: Located<'_>,
    criterion: Criterion,
    direction: Direction,
) -> bool {
    let is_conic =
        this.conversion.method.epsg_code() == Some(codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP);
    let mut candidates: Vec<_> = other.conversion.values.iter().collect();
    let mut is_missing_any = this.conversion.values.len() != candidates.len();

    let is_equivalent_so_far = this.conversion.values.iter().all(|entry| {
        let found = match_parameter(entry, &mut candidates, criterion);
        if matches!(found, Match::Equivalent)
            || is_conic
                && is_standard_parallel(entry)
                && has_swapped_parallels(this.conversion, other.conversion, criterion)
        {
            return true;
        }
        if matches!(found, Match::OtherValue) {
            return false;
        }
        is_missing_any = true;
        is_neutral(entry)
    });

    if is_equivalent_so_far && is_missing_any && direction == Direction::First {
        return is_equivalent(other, this, criterion, Direction::Second);
    }
    if !is_equivalent_so_far && is_conic {
        // Different parallels can still describe the same cone.
        let code = codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP;
        if let (Some(a), Some(b)) = (this.to_method(code), other.to_method(code)) {
            return is_equivalent(
                Located {
                    conversion: &a,
                    ellipsoid: this.ellipsoid,
                },
                Located {
                    conversion: &b,
                    ellipsoid: other.ellipsoid,
                },
                criterion,
                Direction::First,
            );
        }
    }
    is_equivalent_so_far
}

/// Looks for the parameter among the candidates, and removes the one that has
/// the same meaning.
fn match_parameter(
    entry: &OperationParameterValue,
    candidates: &mut Vec<&OperationParameterValue>,
    criterion: Criterion,
) -> Match {
    let position = candidates.iter().position(|candidate| {
        entry
            .parameter
            .is_equivalent_to(&candidate.parameter, criterion)
    });
    let Some(position) = position else {
        return Match::Missing;
    };
    if entry.is_equivalent_to(candidates.remove(position), criterion) {
        Match::Equivalent
    } else {
        Match::OtherValue
    }
}

fn is_standard_parallel(entry: &OperationParameterValue) -> bool {
    matches!(
        entry.parameter.epsg_code(),
        Some(
            codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL | codes::PARAMETER_LATITUDE_2ND_STD_PARALLEL
        )
    )
}

/// The order of the two parallels does not matter.
fn has_swapped_parallels(this: &Conversion, other: &Conversion, criterion: Criterion) -> bool {
    let parallels = |conversion: &Conversion| {
        Some((
            conversion
                .value(codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL)?
                .clone(),
            conversion
                .value(codes::PARAMETER_LATITUDE_2ND_STD_PARALLEL)?
                .clone(),
        ))
    };
    match (parallels(this), parallels(other)) {
        (Some((first, second)), Some((other_first, other_second))) => {
            first.is_equivalent_to(&other_second, criterion)
                && second.is_equivalent_to(&other_first, criterion)
        }
        _ => false,
    }
}

/// A missing parameter is fine if its value changes nothing: 1 for scales, 0 for
/// everything else.
#[allow(clippy::float_cmp)]
fn is_neutral(entry: &OperationParameterValue) -> bool {
    entry.value.as_measure().is_some_and(|measure| {
        let neutral = if measure.unit().kind() == UnitKind::Scale {
            1.0
        } else {
            0.0
        };
        measure.si_value() == neutral
    })
}
