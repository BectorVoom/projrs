// Upstream: PROJ/src/iso19111/io.cpp

//! What the reader asks a catalog.

use serde_json::Value;

use super::member::Object;
use crate::catalog::NameType;
use crate::catalog::lookup::Lookup;
use crate::datum::{Datum, DatumEnsemble};
use crate::number_format::format_number;

/// Replaces the authority of each identifier with a version by its name for
/// that version, such as IAU with 2015 by `IAU_2015`.
pub(super) fn use_versioned_authorities(value: &mut Value, lookup: &Lookup<'_>) {
    match value {
        Value::Object(json) => {
            for (key, value) in json.iter_mut() {
                match value {
                    Value::Object(id) if key == "id" => versioned(id, lookup),
                    Value::Array(ids) if key == "ids" => {
                        for id in ids.iter_mut().filter_map(Value::as_object_mut) {
                            versioned(id, lookup);
                        }
                    }
                    _ => use_versioned_authorities(value, lookup),
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                use_versioned_authorities(value, lookup);
            }
        }
        _ => {}
    }
}

fn versioned(id: &mut Object, lookup: &Lookup<'_>) {
    let version = match id.get("version") {
        Some(Value::String(text)) => text.clone(),
        Some(value) => match value.as_f64() {
            Some(number) => format_number(number),
            None => return,
        },
        None => return,
    };
    let Some(authority) = id.get("authority").and_then(Value::as_str) else {
        return;
    };
    let found = lookup.get(lookup.catalog().versioned_authority(authority, &version));
    if let Some(Some(name)) = found {
        id.insert("authority".to_owned(), Value::String(name));
        id.shift_remove("version");
    }
}

/// The datum of the catalog for a member of an ensemble, by its identifier or
/// name. A newer ensemble may have members that the catalog does not know.
pub(super) fn member_datum(
    member: &Object,
    name: &str,
    lookup: Option<&Lookup<'_>>,
) -> Option<Datum> {
    let lookup = lookup?;
    let by_id = member.get("id").and_then(Value::as_object).and_then(|id| {
        let authority = id.get("authority")?.as_str()?;
        let code = match id.get("code")? {
            Value::String(text) => text.clone(),
            value => value.as_i64()?.to_string(),
        };
        let id = crate::catalog::AuthorityCode::new(authority, code);
        lookup.get(lookup.catalog().datum(&id))
    });
    by_id.or_else(|| {
        let hits = lookup.find("", name, &[NameType::Datum], false, None);
        lookup.get(lookup.catalog().datum(&hits.first()?.id))
    })
}

/// The ensemble of the catalog with a name.
pub(super) fn ensemble_members(name: &str, lookup: &Lookup<'_>) -> Option<Vec<Datum>> {
    let hits = lookup.find("", name, &[NameType::DatumEnsemble], true, Some(1));
    let ensemble = lookup.get(lookup.catalog().datum_ensemble(&hits.first()?.id));
    ensemble
        .as_deref()
        .map(DatumEnsemble::members)
        .map(<[Datum]>::to_vec)
}
