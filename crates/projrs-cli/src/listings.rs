// Upstream: PROJ/src/apps/proj.cpp
// Upstream: PROJ/src/apps/cs2cs.cpp
// Upstream: PROJ/src/apps/geod.cpp

//! The lists that `-l` writes.

use std::io::{self, Write};

use projrs::Context;
use projrs::projrs_core::datum::PRIME_MERIDIANS;

use crate::list_tables::{ELLIPSOID_TEXTS, OPERATION_TEXTS};
use crate::number_output::general;

/// The description of an operation, with all its lines.
pub(crate) fn operation_text(name: &str) -> Option<&'static str> {
    let entry = OPERATION_TEXTS.iter().find(|(id, _)| *id == name)?;
    Some(entry.1)
}

/// The operations that this library has, in the order of upstream.
fn operations() -> impl Iterator<Item = (&'static str, &'static str)> {
    let registered: Vec<_> = projrs::projrs_ops::operations()
        .map(|operation| operation.name)
        .collect();
    OPERATION_TEXTS
        .iter()
        .copied()
        .filter(move |(name, _)| *name == "pipeline" || registered.contains(name))
}

/// Operations that `proj` does not list: those on angles and geocentric ones.
pub(crate) const NOT_ON_A_PLANE: &[&str] = &["latlong", "longlat", "geocent"];

/// `-l` and `-lp`, or `-lP` if `is_long`.
pub(crate) fn write_operations(
    output: &mut dyn Write,
    is_long: bool,
    left_out: &[&str],
) -> io::Result<()> {
    for (name, description) in operations() {
        if left_out.contains(&name) {
            continue;
        }
        let description = if is_long {
            description
        } else {
            description.split('\n').next().unwrap_or_default()
        };
        writeln!(output, "{name} : {description}")?;
    }
    Ok(())
}

/// `-l=name`. Nothing is written for another name.
pub(crate) fn write_operation(output: &mut dyn Write, wanted: &str) -> io::Result<()> {
    if let Some((name, description)) = operations().find(|(name, _)| *name == wanted) {
        writeln!(output, "{name:>9} : {description}")?;
    }
    Ok(())
}

/// `-le`.
pub(crate) fn write_ellipsoids(output: &mut dyn Write) -> io::Result<()> {
    for [name, size, shape, long_name] in ELLIPSOID_TEXTS {
        writeln!(output, "{name:>9} {size:<16} {shape:<16} {long_name}")?;
    }
    Ok(())
}

/// The linear units of the catalog that have a name in PROJ strings, with their
/// factors to the metre. Without a catalog there are none.
pub(crate) fn linear_units(context: &Context) -> Vec<(String, f64, String)> {
    let Ok(catalog) = context.catalog() else {
        return Vec::new();
    };
    let Ok(units) = catalog.search("").units() else {
        return Vec::new();
    };
    units
        .into_iter()
        .filter(|unit| unit.category == "linear" && !unit.is_deprecated)
        .filter_map(|unit| Some((unit.short_name?, unit.factor, unit.name)))
        .collect()
}

/// `-lu`.
pub(crate) fn write_units(output: &mut dyn Write, context: &Context) -> io::Result<()> {
    for (short_name, factor, name) in linear_units(context) {
        let factor = general(factor, 15);
        writeln!(output, "{short_name:>12} {factor:<20} {name}")?;
    }
    Ok(())
}

/// `-lm` of `cs2cs`.
pub(crate) fn write_prime_meridians(
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> io::Result<()> {
    writeln!(
        errors,
        "This list is no longer updated, and some values may conflict with other sources."
    )?;
    for (name, definition) in PRIME_MERIDIANS {
        writeln!(output, "{name:>12} {definition:<30}")?;
    }
    Ok(())
}
