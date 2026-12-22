// Upstream: PROJ/src/iso19111/datum.cpp

use std::fmt;

use super::{Datum, GeodeticDatum, VerticalDatum};
use crate::CoreError;
use crate::metadata::{Identifier, PositionalAccuracy};
use crate::object::{Criterion, ObjectDomain, ObjectProperties};

/// Why datums cannot form an ensemble.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum EnsembleProblem {
    /// There are fewer than two datums.
    TooFewMembers,
    /// The datums are of different kinds.
    DifferentKinds,
    /// The datums are neither geodetic nor vertical.
    UnsupportedKind,
    /// The datums have different ellipsoids.
    DifferentEllipsoids,
    /// The datums have different prime meridians.
    DifferentPrimeMeridians,
}

impl fmt::Display for EnsembleProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooFewMembers => "it needs at least two datums",
            Self::DifferentKinds => "its datums are of different kinds",
            Self::UnsupportedKind => "its datums are neither geodetic nor vertical",
            Self::DifferentEllipsoids => "its datums have different ellipsoids",
            Self::DifferentPrimeMeridians => "its datums have different prime meridians",
        })
    }
}

/// Datums that are the same for uses with low accuracy.
#[derive(Clone, Debug, PartialEq)]
pub struct DatumEnsemble {
    properties: ObjectProperties,
    domains: Vec<ObjectDomain>,
    members: Vec<Datum>,
    positional_accuracy: PositionalAccuracy,
}

impl DatumEnsemble {
    /// Creates an ensemble.
    ///
    /// # Errors
    /// Returns an error if the datums do not fit together.
    pub fn new(
        properties: ObjectProperties,
        members: Vec<Datum>,
        positional_accuracy: PositionalAccuracy,
    ) -> Result<Self, CoreError> {
        check_members(&members).map_err(|problem| CoreError::InvalidDatumEnsemble { problem })?;
        Ok(Self {
            properties,
            domains: Vec::new(),
            members,
            positional_accuracy,
        })
    }

    /// Adds a use of the ensemble.
    #[must_use]
    pub fn with_domain(mut self, domain: ObjectDomain) -> Self {
        self.domains.push(domain);
        self
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// What the ensemble is used for, and where.
    #[must_use]
    pub fn domains(&self) -> &[ObjectDomain] {
        &self.domains
    }

    /// The datums. There are at least two.
    #[must_use]
    pub fn members(&self) -> &[Datum] {
        &self.members
    }

    /// How much the datums differ.
    #[must_use]
    pub const fn positional_accuracy(&self) -> &PositionalAccuracy {
        &self.positional_accuracy
    }

    /// A single datum that stands for the ensemble.
    ///
    /// A database may have a better one under the identifier of the ensemble.
    #[must_use]
    pub fn as_datum(&self) -> Datum {
        let properties = |name: &str| {
            let properties =
                ObjectProperties::new(name).with_deprecated(self.properties.is_deprecated());
            // Only the authority and the code stay, without the version, the
            // citation, and the URI.
            match self.properties.identifiers().first() {
                Some(id) => properties.with_id(match id.code_space() {
                    Some(code_space) => Identifier::new(code_space, id.code()),
                    None => Identifier::from_code(id.code()),
                }),
                None => properties,
            }
        };
        let name = self.properties.name();
        if let Some(Datum::Geodetic(first)) = self.members.first() {
            let mut datum = GeodeticDatum::new(
                properties(single_datum_name(name).unwrap_or(name)),
                first.ellipsoid().clone(),
                first.prime_meridian().clone(),
            );
            datum.common.domains.clone_from(&self.domains);
            Datum::Geodetic(datum)
        } else {
            let mut datum = VerticalDatum::new(properties(name));
            datum.common.domains.clone_from(&self.domains);
            Datum::Vertical(datum)
        }
    }

    /// Compares two ensembles by their names.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.properties
            .is_equivalent_to(&other.properties, criterion)
    }
}

/// The name that a datum had before EPSG made it an ensemble.
fn single_datum_name(ensemble: &str) -> Option<&'static str> {
    Some(match ensemble {
        "World Geodetic System 1984 ensemble" => "World Geodetic System 1984",
        "European Terrestrial Reference System 1989 ensemble" => {
            "European Terrestrial Reference System 1989"
        }
        "Greenland Reference 1996 ensemble" => "Greenland 1996",
        _ => return None,
    })
}

fn check_members(members: &[Datum]) -> Result<(), EnsembleProblem> {
    let [first, others @ ..] = members else {
        return Err(EnsembleProblem::TooFewMembers);
    };
    if others.is_empty() {
        return Err(EnsembleProblem::TooFewMembers);
    }
    for other in others {
        match (first, other) {
            (Datum::Geodetic(first), Datum::Geodetic(other)) => {
                let criterion = Criterion::Strict;
                if !first
                    .ellipsoid()
                    .is_equivalent_to(other.ellipsoid(), criterion)
                {
                    return Err(EnsembleProblem::DifferentEllipsoids);
                }
                if !first
                    .prime_meridian()
                    .is_equivalent_to(other.prime_meridian(), criterion)
                {
                    return Err(EnsembleProblem::DifferentPrimeMeridians);
                }
            }
            (Datum::Vertical(_), Datum::Vertical(_)) => {}
            (Datum::Geodetic(_) | Datum::Vertical(_), _) => {
                return Err(EnsembleProblem::DifferentKinds);
            }
            _ => return Err(EnsembleProblem::UnsupportedKind),
        }
    }
    Ok(())
}
