//! PROJ strings from the `+` parameters of a command line.

/// Joins parameters to one PROJ string. A value with spaces is quoted.
pub(crate) fn join_parameters(parameters: &[String]) -> String {
    let quoted = parameters.iter().map(|word| match word.split_once('=') {
        Some((key, value)) if value.contains(char::is_whitespace) && !value.starts_with('"') => {
            format!("{key}=\"{}\"", value.replace('"', "\"\""))
        }
        _ => word.clone(),
    });
    quoted.collect::<Vec<_>>().join(" ")
}
