//! Replays the runs of `docs/design/quint/batch_run.qnt`, and the table that
//! `docs/design/lean/Projrs/SavedSlots.lean` proves right.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

use projrs_compute::{Failures, FallbackReason, Gpus, Threads, Unavailable, run_batch};
use projrs_core::compute_settings::{Backend, BackendChoice, ComputeSettings, Fallback};
use projrs_core::device_program::{OpCode, Program};
use projrs_core::{Coord, TransformError};
use serde::Deserialize;

fn read(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/models");
    std::fs::read_to_string(root.join(name)).unwrap()
}

#[derive(Deserialize)]
struct Runs {
    cases: Vec<Run>,
}

#[derive(Debug, Deserialize)]
struct Run {
    backend: String,
    fallback: String,
    points: usize,
    obstacle: String,
    states: BTreeMap<String, String>,
    asked: Vec<String>,
    reason: String,
    writers: Vec<String>,
}

const BACKENDS: [(&str, Backend); 4] = [
    ("cpu", Backend::Cpu),
    ("cuda", Backend::Cuda),
    ("rocm", Backend::Rocm),
    ("wgpu", Backend::Wgpu),
];

fn backend(name: &str) -> Backend {
    BACKENDS.iter().find(|(known, _)| *known == name).unwrap().1
}

fn name(backend: Backend) -> &'static str {
    BACKENDS
        .iter()
        .find(|(_, known)| *known == backend)
        .unwrap()
        .0
}

fn reason(text: &str) -> Option<FallbackReason> {
    Some(match text {
        "" => return None,
        "absent" => Unavailable::NoDevice.into(),
        "not compiled" => Unavailable::NotCompiled.into(),
        "no f64" => Unavailable::NoDoublePrecision.into(),
        "no kernel" => FallbackReason::NoKernel { operation: "x" },
        "several operations" => FallbackReason::SeveralOperations,
        "device failed" => FallbackReason::DeviceFailed {
            problem: "lost".to_owned(),
        },
        "out of range" => FallbackReason::PointOutOfRange,
        _ => panic!("{text}"),
    })
}

/// GPUs that do what the model says.
struct Played<'a> {
    run: &'a Run,
    asked: RefCell<Vec<Backend>>,
}

impl Gpus for Played<'_> {
    fn are_compiled_in(&self) -> bool {
        true
    }

    fn availability(&self, backend: Backend, _: &ComputeSettings) -> Result<(), Unavailable> {
        self.asked.borrow_mut().push(backend);
        match reason(&self.run.states[name(backend)].replace("ready", "")) {
            None => Ok(()),
            Some(FallbackReason::Unavailable(problem)) => Err(problem),
            Some(other) => panic!("{other}"),
        }
    }

    fn transform(
        &self,
        backend: Backend,
        _: &ComputeSettings,
        _: &Threads,
        _: &Program,
        coords: &[Coord],
    ) -> Result<(Vec<Coord>, Failures), FallbackReason> {
        match reason(&self.run.reason) {
            Some(problem) => Err(problem),
            None => Ok((vec![written_by(backend); coords.len()], Vec::new())),
        }
    }
}

/// A point that shows who wrote it.
fn written_by(backend: Backend) -> Coord {
    let index = BACKENDS.iter().position(|(_, known)| *known == backend);
    Coord::from_xy(index.unwrap() as f64, 0.0)
}

#[test]
fn batch_runs() {
    let runs: Runs = serde_json::from_str(&read("batch_run.json")).unwrap();
    assert!(runs.cases.len() > 30);
    for run in &runs.cases {
        let settings = ComputeSettings {
            backend: match run.backend.as_str() {
                "auto" => BackendChoice::Auto,
                other => BackendChoice::Named(backend(other)),
            },
            fallback: match run.fallback.as_str() {
                "cpu" => Some(Fallback::Cpu),
                "error" => Some(Fallback::Error),
                _ => None,
            },
            min_points: 2,
            ..ComputeSettings::default()
        };
        let gpus = Played {
            run,
            asked: RefCell::default(),
        };
        let program = || match run.obstacle.as_str() {
            "none" => Ok(Program::new()),
            obstacle => Err(reason(obstacle).unwrap()),
        };
        let transform = |_| Ok::<_, TransformError>(written_by(Backend::Cpu));
        let input = Coord::from_xy(-1.0, 0.0);
        let mut points = vec![input; run.points];
        let threads = Threads::new(Some(1));
        let result = run_batch(
            &settings,
            &threads,
            &gpus,
            &mut points,
            &program,
            &transform,
        );
        let asked: Vec<_> = gpus.asked.into_inner().into_iter().map(name).collect();
        assert_eq!(asked, run.asked, "{run:?}");
        if let Some(writer) = run.writers.first() {
            let (report, failures) = result.unwrap();
            assert_eq!(name(report.backend), writer, "{run:?}");
            assert_eq!(report.fallback, reason(&run.reason), "{run:?}");
            assert_eq!(failures, []);
            assert_eq!(points, vec![written_by(backend(writer)); run.points]);
        } else {
            assert_eq!(Some(result.unwrap_err().reason), reason(&run.reason));
            assert_eq!(points, vec![input; run.points], "an error changes nothing");
        }
    }
}

/// A driver that panics is a device that failed.
#[test]
fn a_panic_of_a_driver() {
    struct Panics;
    impl Gpus for Panics {
        fn are_compiled_in(&self) -> bool {
            true
        }
        fn availability(&self, _: Backend, _: &ComputeSettings) -> Result<(), Unavailable> {
            Ok(())
        }
        fn transform(
            &self,
            _: Backend,
            _: &ComputeSettings,
            _: &Threads,
            _: &Program,
            _: &[Coord],
        ) -> Result<(Vec<Coord>, Failures), FallbackReason> {
            panic!("a test")
        }
    }
    let settings = ComputeSettings {
        min_points: 0,
        ..ComputeSettings::default()
    };
    let mut points = [Coord::default(); 3];
    let threads = Threads::default();
    let program = || Ok(Program::new());
    let transform = |_| Ok(Coord::from_xy(1.0, 1.0));
    let (report, _) = run_batch(
        &settings,
        &threads,
        &Panics,
        &mut points,
        &program,
        &transform,
    )
    .unwrap();
    assert_eq!(report.backend, Backend::Cpu);
    assert!(matches!(
        report.fallback,
        Some(FallbackReason::DeviceFailed { .. })
    ));
    assert_eq!(points, [Coord::from_xy(1.0, 1.0); 3]);
}

#[test]
fn slots_of_saved_components() {
    let text = read("saved_slots.txt");
    let mut count = 0;
    for line in text.lines().filter(|line| !line.starts_with('#')) {
        let (actions, expected) = line.split_once(' ').unwrap();
        let mut program = Program::new();
        for action in actions.chars() {
            match action {
                '0' => assert!(program.save([true, false, false, false])),
                '1' => assert!(program.save([false, true, false, false])),
                'x' => program.restore([true, false, false, false]),
                'y' => program.restore([false, true, false, false]),
                _ => panic!("{line}"),
            }
        }
        let written = program.instructions().iter().map(|one| match one.code {
            OpCode::Save { component, slot } => format!("s{component}{slot}"),
            OpCode::Load { component, slot } => format!("l{component}{slot}"),
            other => panic!("{other:?}"),
        });
        assert_eq!(written.collect::<Vec<_>>().join(","), expected, "{actions}");
        count += 1;
    }
    assert_eq!(count, 4 + 16 + 64 + 256 + 1_024);
}

#[test]
fn a_program_without_a_free_slot() {
    let mut program = Program::new();
    for _ in 0..Program::MAX_SLOTS / 4 {
        assert!(program.save([true; 4]));
    }
    assert!(!program.save([true, false, false, false]));
    program.restore([false, true, false, false]);
    assert!(program.save([true, false, false, false]));
    assert_eq!(program.slots(), Program::MAX_SLOTS);
}
