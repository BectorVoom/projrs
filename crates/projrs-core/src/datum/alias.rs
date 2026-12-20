// Upstream: PROJ/src/iso19111/datum.cpp

use crate::metadata::{Identifier, is_equivalent_name};
use crate::object::{AliasSource, ObjectProperties};

/// The start of the names that upstream makes up for nameless datums.
const UNKNOWN_BASED_ON: &str = "Unknown based on ";

/// Returns whether two different names mean the same geodetic datum.
pub(super) fn is_same_datum_name(
    datum: &ObjectProperties,
    other: &ObjectProperties,
    aliases: Option<&dyn AliasSource>,
) -> bool {
    // Esri writes `D_` before names of datums.
    match (esri_name(datum.name()), esri_name(other.name())) {
        (Some(name), None) => {
            is_equivalent_name(name, other.name())
                || is_same_name((datum, name), (other, other.name()), aliases)
        }
        (None, Some(name)) => {
            is_equivalent_name(datum.name(), name)
                || is_same_name((datum, datum.name()), (other, name), aliases)
        }
        _ => is_same_name((datum, datum.name()), (other, other.name()), aliases),
    }
}

fn esri_name(name: &str) -> Option<&str> {
    let (prefix, rest) = name.split_at_checked(2)?;
    prefix.eq_ignore_ascii_case("D_").then_some(rest)
}

fn is_same_name(
    (datum, name): (&ObjectProperties, &str),
    (other, other_name): (&ObjectProperties, &str),
    aliases: Option<&dyn AliasSource>,
) -> bool {
    if name == other_name || name == "unknown" || other_name == "unknown" {
        return true;
    }
    if is_made_up(name) || is_made_up(other_name) {
        return false;
    }
    aliases.is_some_and(|aliases| {
        let both_belong_to = |datum: &ObjectProperties| {
            datum.identifiers().first().is_some_and(|id| {
                let known = known_names(id, aliases);
                is_one_of(name, &known) && is_one_of(other_name, &known)
            })
        };
        both_belong_to(datum)
            || both_belong_to(other)
            || is_one_of(other_name, &aliases.datum_aliases_by_name(name))
            || is_one_of(name, &aliases.datum_aliases_by_name(other_name))
    })
}

fn is_made_up(name: &str) -> bool {
    name.get(..UNKNOWN_BASED_ON.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(UNKNOWN_BASED_ON))
}

fn known_names(id: &Identifier, aliases: &dyn AliasSource) -> Vec<String> {
    let mut names = aliases.datum_aliases(id);
    names.extend(aliases.datum_name(id));
    names
}

fn is_one_of(name: &str, names: &[String]) -> bool {
    names.iter().any(|known| is_equivalent_name(name, known))
}
