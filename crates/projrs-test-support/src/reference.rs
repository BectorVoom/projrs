use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use projrs_core::Coord;

use crate::Tolerance;

/// Direction in which a reference file applies its operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// The forward direction of the operation.
    Forward,
    /// The inverse direction of the operation.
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
    /// Whether the points have `z` and `t`. Without them, both are 0, and the
    /// outputs hold only `x` and `y`.
    pub is_four_dimensional: bool,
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
        let mut is_four_dimensional = None;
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
                let (point, is_four) =
                    parse_point(line).with_context(|| format!("bad line `{line}`"))?;
                ensure!(
                    *is_four_dimensional.get_or_insert(is_four) == is_four,
                    "points with different dimensions"
                );
                points.push(point);
            }
        }
        ensure!(!points.is_empty(), "no points");
        Ok(Self {
            definition: definition.context("no definition")?,
            direction: direction.context("no direction")?,
            tolerance: tolerance.context("no tolerance")?,
            is_four_dimensional: is_four_dimensional.unwrap_or(false),
            points,
        })
    }
}

/// Reads a line, and whether it has four dimensions.
fn parse_point(line: &str) -> Result<(ReferencePoint, bool)> {
    let fields: Vec<&str> = line.split(' ').collect();
    let Some((error_code, numbers)) = fields.split_last() else {
        bail!("empty line");
    };
    let float = |digits: &&str| -> Result<f64> {
        ensure!(digits.len() == 16, "expected 16 hexadecimal digits");
        Ok(f64::from_bits(u64::from_str_radix(digits, 16)?))
    };
    let numbers: Vec<f64> = numbers.iter().map(float).collect::<Result<_>>()?;
    let (input, expected, is_four) = match numbers[..] {
        [x, y, expected_x, expected_y] => (
            Coord::from_xy(x, y),
            Coord::from_xy(expected_x, expected_y),
            false,
        ),
        [x, y, z, t, expected_x, expected_y, expected_z, expected_t] => (
            Coord::new(x, y, z, t),
            Coord::new(expected_x, expected_y, expected_z, expected_t),
            true,
        ),
        _ => bail!("expected 5 or 9 fields, found {}", fields.len()),
    };
    let point = ReferencePoint {
        input,
        expected,
        error_code: error_code.parse()?,
    };
    Ok((point, is_four))
}
