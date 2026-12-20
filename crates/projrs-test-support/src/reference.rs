use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use projrs_core::Coord;

use crate::Tolerance;

/// Direction in which a reference file applies its operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// Geographic to projected.
    Forward,
    /// Projected to geographic.
    Inverse,
}

/// One input and the output that upstream produced for it.
#[derive(Clone, Copy, Debug)]
pub struct ReferencePoint {
    /// Input coordinate.
    pub input: Coord,
    /// Upstream output; `+∞` if upstream failed.
    pub expected: Coord,
    /// Upstream `PROJ_ERR_*` value, or 0.
    pub error_code: i32,
}

/// Contents of one file in `tests/data/reference`.
#[derive(Clone, Debug)]
pub struct Reference {
    /// PROJ string of the operation.
    pub definition: String,
    /// Direction of the transformation.
    pub direction: Direction,
    /// Tolerance class to apply.
    pub tolerance: Tolerance,
    /// Inputs and outputs.
    pub points: Vec<ReferencePoint>,
}

impl Reference {
    /// Reads a reference file.
    ///
    /// # Errors
    /// Returns an error if the file is missing or malformed.
    pub fn load(path: &Path) -> Result<Self> {
        let text =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("cannot parse {}", path.display()))
    }

    /// Parses the text of a reference file.
    ///
    /// # Errors
    /// Returns an error if a header is missing or a line is malformed.
    pub fn parse(text: &str) -> Result<Self> {
        let (mut definition, mut direction, mut tolerance) = (None, None, None);
        let mut points = Vec::new();
        for line in text.lines() {
            if let Some(header) = line.strip_prefix("# ") {
                let (key, value) = header.split_once(": ").context("malformed header")?;
                match key {
                    "definition" => definition = Some(value.to_owned()),
                    "direction" => {
                        direction = Some(match value {
                            "forward" => Direction::Forward,
                            "inverse" => Direction::Inverse,
                            other => bail!("unknown direction `{other}`"),
                        });
                    }
                    "tolerance" => tolerance = Some(value.parse()?),
                    other => bail!("unknown header `{other}`"),
                }
            } else {
                points.push(parse_point(line).with_context(|| format!("bad line `{line}`"))?);
            }
        }
        ensure!(!points.is_empty(), "no points");
        Ok(Self {
            definition: definition.context("no definition")?,
            direction: direction.context("no direction")?,
            tolerance: tolerance.context("no tolerance")?,
            points,
        })
    }
}

fn parse_point(line: &str) -> Result<ReferencePoint> {
    let fields: Vec<&str> = line.split(' ').collect();
    let [x, y, expected_x, expected_y, error_code] = fields[..] else {
        bail!("expected 5 fields, found {}", fields.len());
    };
    let float = |digits: &str| -> Result<f64> {
        ensure!(digits.len() == 16, "expected 16 hexadecimal digits");
        Ok(f64::from_bits(u64::from_str_radix(digits, 16)?))
    };
    Ok(ReferencePoint {
        input: Coord::from_xy(float(x)?, float(y)?),
        expected: Coord::from_xy(float(expected_x)?, float(expected_y)?),
        error_code: error_code.parse()?,
    })
}
