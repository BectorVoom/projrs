// Upstream: PROJ/src/apps/gie.cpp

//! One `operation` block while it runs.

use std::path::Path;

use projrs_core::{Coord, IoUnits, Operation};
use projrs_ops::{OperationError, ProjOperation};
use projrs_test_support::{
    GieCommand, column, errno_from_name, parse_document, read_coord, read_number,
};

use super::compare::{convert_angles, read_tolerance, surface_distance, to_coord, xyz_distance};
use super::{FileSummary, GieResources, WaitingBlock, gie_files, static_waiting_reason};

/// One `operation` block while it runs.
#[derive(Debug)]
pub(crate) struct Runner {
    operation: Option<ProjOperation>,
    operation_text: String,
    operation_lineno: usize,
    direction_forward: bool,
    tolerance: f64,
    ignore: i32,
    errno: i32,
    accepted: [f64; 4],
    accepted_dims: usize,
    skip_test: Option<String>,
    waiting_reason: Option<String>,
    summary: FileSummary,
}

/// Error code that no operation reports, as `pjd_err_dont_skip`.
const IGNORED: i32 = 5555;

impl Runner {
    fn new(file: &str) -> Self {
        Self {
            operation: None,
            operation_text: String::new(),
            operation_lineno: 0,
            direction_forward: true,
            tolerance: 0.0005,
            ignore: IGNORED,
            errno: 0,
            accepted: [0.0; 4],
            accepted_dims: 0,
            skip_test: None,
            waiting_reason: None,
            summary: FileSummary {
                file: file.to_owned(),
                ..FileSummary::default()
            },
        }
    }

    fn start_operation(&mut self, command: &GieCommand) {
        self.finish_block();
        self.operation_lineno = command.lineno;
        self.operation_text = command.args.clone();
        self.direction_forward = true;
        self.tolerance = 0.0005;
        self.ignore = IGNORED;
        self.errno = 0;
        // The accepted point stays, as in `gie.cpp`.
        self.skip_test = None;
        self.waiting_reason = static_waiting_reason(&command.args);
        if self.waiting_reason.is_none() {
            match ProjOperation::with_resources(&command.args, &GieResources::new()) {
                Ok(operation) => self.operation = Some(operation),
                Err(error) => {
                    self.errno = error.upstream_code();
                    self.operation = None;
                    if let OperationError::UnknownOperation { name } = &error {
                        self.waiting_reason = Some(name.clone());
                    } else if matches!(error, OperationError::ResourceNotFound { .. }) {
                        self.waiting_reason = Some(command.args.clone());
                    }
                }
            }
        } else {
            self.operation = None;
        }
    }

    fn start_crs_block(&mut self, lineno: usize) {
        self.finish_block();
        self.operation_lineno = lineno;
        self.operation_text = "crs_to_crs".to_owned();
        self.operation = None;
        self.waiting_reason = Some("crs".to_owned());
    }

    fn finish_block(&mut self) {
        if self.operation_lineno == 0 {
            return;
        }
        if let Some(reason) = self.waiting_reason.take() {
            self.summary.waiting.push(WaitingBlock {
                lineno: self.operation_lineno,
                operation: std::mem::take(&mut self.operation_text),
                reason,
            });
        }
        self.operation = None;
        self.operation_lineno = 0;
        self.operation_text.clear();
    }

    fn failure(&mut self, lineno: usize, detail: String) {
        self.errno = 0;
        self.summary
            .failures
            .push(format!("{}:{lineno}: {detail}", self.summary.file));
    }

    fn success(&mut self) {
        self.errno = 0;
        self.summary.passed += 1;
    }

    fn skip(&mut self) {
        self.summary.skipped += 1;
    }

    fn dispatch(&mut self, command: &GieCommand, crs: &mut CrsPair) {
        if self.skip_test.is_some() {
            if command.tag == "expect" {
                self.skip();
            }
            return;
        }
        match command.tag.as_str() {
            "operation" => {
                crs.clear();
                self.start_operation(command);
            }
            "crs_src" => {
                crs.src = command.args.clone();
                if crs.ready() {
                    self.start_crs_block(command.lineno);
                }
            }
            "crs_dst" => {
                crs.dst = command.args.clone();
                if crs.ready() {
                    self.start_crs_block(command.lineno);
                }
            }
            "direction" => {
                let first = command.args.trim_start().chars().next().unwrap_or('f');
                match first {
                    'F' | 'f' => self.direction_forward = true,
                    'I' | 'i' | 'R' | 'r' => self.direction_forward = false,
                    _ => {}
                }
            }
            "tolerance" => {
                let tolerance = read_tolerance(&command.args);
                self.tolerance = if tolerance.is_infinite() {
                    0.0005
                } else {
                    tolerance
                };
            }
            "ignore" => self.ignore = errno_from_name(column(&command.args, 1)),
            "require_grid" => {
                let reason = format!("grid:{}", column(&command.args, 1));
                self.skip_test = Some(reason.clone());
                if self.waiting_reason.is_none() {
                    self.waiting_reason = Some(reason);
                }
            }
            "use_proj4_init_rules" => {}
            "accept" => {
                let (values, count) = read_coord(&command.args);
                if count > 1 {
                    self.accepted = values;
                } else {
                    self.accepted = [f64::INFINITY; 4];
                }
                self.accepted_dims = count;
            }
            "expect" => self.expect(command),
            "roundtrip" => self.roundtrip(command),
            "echo" | "banner" | "verbose" => {}
            _ => {}
        }
    }

    fn input_is_angular(&self) -> bool {
        let Some(operation) = &self.operation else {
            return false;
        };
        if self.direction_forward {
            operation.input_units() == IoUnits::Radians
        } else {
            operation.output_units() == IoUnits::Radians
        }
    }

    fn output_is_angular(&self) -> bool {
        let Some(operation) = &self.operation else {
            return false;
        };
        if self.direction_forward {
            operation.output_units() == IoUnits::Radians
        } else {
            operation.input_units() == IoUnits::Radians
        }
    }

    fn output_is_degrees(&self) -> bool {
        let Some(operation) = &self.operation else {
            return false;
        };
        if self.direction_forward {
            operation.output_units() == IoUnits::Degrees
        } else {
            operation.input_units() == IoUnits::Degrees
        }
    }

    /// The `axis` parameter of the operation, or the default.
    fn axis(&self) -> &str {
        for word in self.operation_text.split_whitespace() {
            if let Some(axis) = word.strip_prefix("axis=") {
                return axis;
            }
        }
        "enut"
    }

    /// Converts angular components to radians, as `torad_coord` does: the
    /// `axis` parameter counts when the direction is inverse.
    fn to_radians(&self, values: [f64; 4]) -> [f64; 4] {
        let axis = if self.direction_forward {
            "enut"
        } else {
            self.axis()
        };
        convert_angles(values, axis, true)
    }

    /// Converts angular components to degrees, as `todeg_coord` does: the
    /// `axis` parameter counts when the direction is forward.
    fn to_degrees(&self, values: [f64; 4]) -> [f64; 4] {
        let axis = if self.direction_forward {
            self.axis()
        } else {
            "enut"
        };
        convert_angles(values, axis, false)
    }

    fn transform_dir(&mut self, forward: bool, input: Coord) -> (Coord, i32) {
        let Some(operation) = &self.operation else {
            return (Coord::ERROR, self.errno);
        };
        let result = if forward {
            operation.forward(input)
        } else {
            operation.inverse(input)
        };
        match result {
            Ok(output) => {
                self.errno = 0;
                (output, 0)
            }
            Err(error) => {
                let code = error.upstream_code();
                self.errno = code;
                (Coord::ERROR, code)
            }
        }
    }

    fn transform(&mut self, input: Coord) -> (Coord, i32) {
        let forward = self.direction_forward;
        self.transform_dir(forward, input)
    }

    fn expect(&mut self, command: &GieCommand) {
        if self.waiting_reason.is_some() {
            self.skip();
            return;
        }
        let words: Vec<&str> = command.args.split_whitespace().collect();
        let expect_failure = words.first() == Some(&"failure");
        let expect_errno = if expect_failure && words.get(1) == Some(&"errno") {
            errno_from_name(words.get(2).unwrap_or(&""))
        } else {
            0
        };
        if self.ignore == self.errno {
            self.skip();
            return;
        }
        if self.operation.is_none() {
            if expect_failure {
                if expect_errno != 0 && self.errno != expect_errno {
                    let got = self.errno;
                    self.failure(
                        command.lineno,
                        format!(
                            "line {}: got errno {got}, expected {expect_errno}",
                            self.operation_lineno
                        ),
                    );
                } else {
                    self.success();
                }
            } else {
                let code = self.errno;
                self.failure(
                    command.lineno,
                    format!(
                        "invalid operation in line {} (errno {code})",
                        self.operation_lineno
                    ),
                );
            }
            return;
        }
        let input = to_coord(if self.input_is_angular() {
            self.to_radians(self.accepted)
        } else {
            self.accepted
        });
        if expect_failure {
            let (_, code) = self.transform(input);
            if expect_errno != 0 {
                if code == expect_errno {
                    self.success();
                } else {
                    self.failure(
                        command.lineno,
                        format!("got errno {code}, expected {expect_errno}"),
                    );
                }
            } else if code != 0 {
                self.success();
            } else {
                self.failure(
                    command.lineno,
                    format!(
                        "failed to fail; operation in line {}",
                        self.operation_lineno
                    ),
                );
            }
            return;
        }
        let (expected, dims) = read_coord(&command.args);
        if dims < 2 || expected[0] == f64::INFINITY {
            self.failure(command.lineno, format!("too few args: {}", command.args));
            return;
        }
        let Some(ellipsoid) = self
            .operation
            .as_ref()
            .map(|operation| *operation.ellipsoid())
        else {
            self.failure(command.lineno, "missing operation".to_owned());
            return;
        };
        let angular = self.output_is_angular();
        let degrees = self.output_is_degrees();
        let want = to_coord(if angular || degrees {
            self.to_radians(expected)
        } else {
            expected
        });
        let (mut got, _) = self.transform(input);
        if dims < 4 {
            got.t = 0.0;
        }
        if dims < 3 {
            got.z = 0.0;
        }
        let shown = if angular {
            self.to_degrees([got.x, got.y, got.z, got.t])
        } else {
            [got.x, got.y, got.z, got.t]
        };
        let distance = if got.x.is_nan() && want.x.is_nan() {
            0.0
        } else if angular {
            surface_distance(&want, &got, &ellipsoid)
        } else if degrees {
            let got_radians = to_coord(self.to_radians([got.x, got.y, got.z, got.t]));
            surface_distance(&want, &got_radians, &ellipsoid)
        } else {
            xyz_distance(&want, &got)
        };
        if distance <= self.tolerance {
            if dims == 4 && (want.t - got.t).abs() > 1e-4 {
                self.failure(
                    command.lineno,
                    format!("expected {}, got {shown:?} (time differs)", command.args),
                );
            } else {
                self.success();
            }
        } else {
            let deviation = if distance > 1e3 {
                999999.999999
            } else {
                1000.0 * distance
            };
            self.failure(
                command.lineno,
                format!(
                    "expected {}, got {shown:?} (deviation {deviation:.6} mm, allowed {:.6} mm)",
                    command.args,
                    1000.0 * self.tolerance,
                ),
            );
        }
    }

    fn roundtrip(&mut self, command: &GieCommand) {
        if self.waiting_reason.is_some() {
            self.skip();
            return;
        }
        if self.operation.is_none() {
            if self.ignore == self.errno {
                self.skip();
            } else {
                self.failure(command.lineno, "roundtrip without an operation".to_owned());
            }
            return;
        }
        let (count, end) = read_number(&command.args);
        let trips = if end.as_ptr() == command.args.as_ptr() {
            100
        } else if count < 1.0 || count > 1_000_000.0 {
            self.failure(command.lineno, format!("invalid roundtrip count {count}"));
            return;
        } else {
            count as i32
        };
        let tolerance = {
            let limit = read_tolerance(end);
            if limit.is_infinite() {
                self.tolerance
            } else {
                limit
            }
        };
        let forward = self.direction_forward;
        let mut point = to_coord(if self.input_is_angular() {
            self.to_radians(self.accepted)
        } else {
            self.accepted
        });
        let start = point;
        let (mut next, _) = self.transform_dir(forward, point);
        point = next;
        for _ in 0..trips - 1 {
            (next, _) = self.transform_dir(!forward, point);
            point = next;
            (next, _) = self.transform_dir(forward, point);
            point = next;
        }
        (next, _) = self.transform_dir(!forward, point);
        point = next;
        let Some(ellipsoid) = self
            .operation
            .as_ref()
            .map(|operation| *operation.ellipsoid())
        else {
            self.failure(command.lineno, "missing operation".to_owned());
            return;
        };
        let distance = if start.has_nan()
            && point.x.is_nan()
            && point.y.is_nan()
            && point.z.is_nan()
            && point.t.is_nan()
        {
            0.0
        } else if self.input_is_angular() {
            surface_distance(&start, &point, &ellipsoid)
        } else {
            xyz_distance(&start, &point)
        };
        if (distance.is_nan() && tolerance.is_nan()) || distance <= tolerance {
            self.success();
        } else {
            self.failure(
                command.lineno,
                format!(
                    "roundtrip deviation {:.6} mm, allowed {:.6} mm",
                    1000.0 * distance,
                    1000.0 * tolerance
                ),
            );
        }
    }
}

/// The `crs_src` and `crs_dst` texts of a block that needs the transformer.
#[derive(Debug, Default)]
pub(crate) struct CrsPair {
    src: String,
    dst: String,
}

impl CrsPair {
    fn clear(&mut self) {
        self.src.clear();
        self.dst.clear();
    }

    fn ready(&mut self) -> bool {
        if self.src.is_empty() || self.dst.is_empty() {
            return false;
        }
        self.clear();
        true
    }
}

/// Runs one file and collects its summary.
#[must_use]
pub fn run_file(path: &Path) -> FileSummary {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut runner = Runner::new(&name);
    let mut crs = CrsPair::default();
    let Ok(text) = std::fs::read_to_string(path) else {
        runner.failure(0, "cannot read file".to_owned());
        return runner.summary;
    };
    for section in parse_document(&text) {
        for command in &section.commands {
            if command.tag == "skip" {
                runner.finish_block();
                return runner.summary;
            }
            runner.dispatch(command, &mut crs);
        }
        if let Some((lineno, line)) = section.broken {
            runner.failure(lineno, format!("unsupported command line: {line}"));
            runner.finish_block();
            return runner.summary;
        }
    }
    runner.finish_block();
    runner.summary
}

/// Runs all `.gie` and `.gigs` files.
#[must_use]
pub fn run_all() -> Vec<FileSummary> {
    gie_files().iter().map(|path| run_file(path)).collect()
}
