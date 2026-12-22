// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Which parameters of a method are missing or unexpected.

use super::mapping_table::{OTHER_METHODS, PROJECTION_METHODS};
use super::{Conversion, MethodMapping, Transformation, codes};
use crate::metadata::is_equivalent_name;

impl Conversion {
    /// Tells what differs from the known description of the method: an unknown
    /// method, other names or codes, and missing or unexpected parameters. The
    /// texts are those of upstream's `validateParameters`.
    #[must_use]
    pub fn validate_parameters(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let method = self.method();
        let name = method.properties().name();
        let code = method.epsg_code();
        let find = |mappings: &'static [MethodMapping]| {
            mappings
                .iter()
                .find(|mapping| code == Some(mapping.epsg_code))
                .or_else(|| {
                    mappings
                        .iter()
                        .find(|mapping| is_equivalent_name(mapping.wkt2_name, name))
                })
        };
        let Some(mapping) = find(&PROJECTION_METHODS).or_else(|| find(&OTHER_METHODS)) else {
            problems.push(format!("Unknown method {name}"));
            return problems;
        };
        let official = mapping.wkt2_name;
        if official != name {
            problems.push(if is_equivalent_name(official, name) {
                format!("Method name {name} is equivalent to official {official} but not strictly equal")
            } else {
                format!("Method name {name}, matched to {official}, through its EPSG code has not an equivalent name")
            });
        }
        if let Some(code) = code
            && code != mapping.epsg_code
        {
            let expected = mapping.epsg_code;
            problems.push(format!(
                "Method of EPSG code {code} does not match official code ({expected})"
            ));
        }

        let is_equidistant_cylindrical = matches!(
            code,
            Some(
                codes::METHOD_EQUIDISTANT_CYLINDRICAL
                    | codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL
            )
        );
        for expected in mapping.parameters {
            let official = expected.wkt2_name;
            let found = self.values().iter().find(|value| {
                let parameter = &value.parameter;
                (expected.epsg_code != 0 && parameter.epsg_code() == Some(expected.epsg_code))
                    || parameter.properties().name().eq_ignore_ascii_case(official)
            });
            let Some(found) = found else {
                // GDAL and PROJ add this parameter, which EPSG does not have.
                if !(is_equidistant_cylindrical
                    && expected.epsg_code == codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
                {
                    problems.push(format!("Cannot find expected parameter {official}"));
                }
                continue;
            };
            let name = found.parameter.properties().name();
            if official != name {
                problems.push(if name.eq_ignore_ascii_case(official) {
                    format!("Parameter name {name} is equivalent to official {official} but not strictly equal")
                } else {
                    format!("Parameter name {name}, matched to {official}, through its EPSG code has not an equivalent name")
                });
            }
            if let Some(code) = found.parameter.epsg_code()
                && code != expected.epsg_code
            {
                let official = expected.epsg_code;
                problems.push(format!(
                    "Parameter of EPSG code {code} does not match official code ({official})"
                ));
            }
        }

        for value in self.values() {
            let parameter = &value.parameter;
            let name = parameter.properties().name();
            // Upstream's `getMapping`.
            let is_expected = mapping.parameters.iter().any(|expected| {
                parameter.epsg_code() == Some(expected.epsg_code)
                    || is_equivalent_name(expected.wkt2_name, name)
            });
            if !is_expected {
                problems.push(format!(
                    "Parameter {name} found but not expected for this method"
                ));
            }
        }
        problems
    }
}

impl Transformation {
    /// As [`Conversion::validate_parameters`].
    #[must_use]
    pub fn validate_parameters(&self) -> Vec<String> {
        self.operation().validate_parameters()
    }
}
