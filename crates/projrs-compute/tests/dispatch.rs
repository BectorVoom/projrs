//! Every rule of `docs/DESIGN.md` section 4.6 has a test here.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::cell::RefCell;

use projrs_compute::{
    BatchFacts, Choice, ComputeError, Engine, FallbackReason, Unavailable, choose_backend,
    fall_back,
};
use projrs_core::compute_settings::{Backend, BackendChoice, ComputeSettings, Fallback, Precision};
use projrs_core::device_program::Program;
use projrs_core::{Coord, TransformError};

const NO_KERNEL: FallbackReason = FallbackReason::NoKernel { operation: "robin" };

fn settings(backend: BackendChoice, fallback: Option<Fallback>) -> ComputeSettings {
    ComputeSettings {
        backend,
        fallback,
        min_points: 100,
        ..ComputeSettings::default()
    }
}

/// Chooses with these backends, and also returns which were asked for.
fn choose(
    settings: &ComputeSettings,
    points: usize,
    obstacle: Option<FallbackReason>,
    present: &[Backend],
) -> (Result<Choice, ComputeError>, Vec<Backend>) {
    let asked = RefCell::new(Vec::new());
    let availability = |backend| {
        asked.borrow_mut().push(backend);
        if present.contains(&backend) {
            Ok(())
        } else {
            Err(Unavailable::NoDevice)
        }
    };
    let facts = BatchFacts { points, obstacle };
    let choice = choose_backend(settings, &facts, &availability);
    (choice, asked.into_inner())
}

fn on(backend: Backend) -> Result<Choice, ComputeError> {
    Ok(Choice {
        backend,
        reason: None,
    })
}

fn on_cpu_because(reason: FallbackReason) -> Result<Choice, ComputeError> {
    Ok(Choice {
        backend: Backend::Cpu,
        reason: Some(reason),
    })
}

#[test]
fn auto_takes_the_first_gpu_in_order() {
    use Backend::{Cuda, Rocm, Wgpu};
    let auto = settings(BackendChoice::Auto, None);
    assert_eq!(
        choose(&auto, 100, None, &[Wgpu, Rocm, Cuda]),
        (on(Cuda), vec![Cuda])
    );
    assert_eq!(
        choose(&auto, 100, None, &[Wgpu, Rocm]),
        (on(Rocm), vec![Cuda, Rocm])
    );
    assert_eq!(
        choose(&auto, 100, None, &[Wgpu]),
        (on(Wgpu), vec![Cuda, Rocm, Wgpu])
    );
    let nothing = choose(&auto, 100, None, &[]).0;
    assert_eq!(nothing, on_cpu_because(Unavailable::NoDevice.into()));
}

#[test]
fn auto_leaves_small_batches_to_the_cpu() {
    let auto = settings(BackendChoice::Auto, None);
    let (choice, asked) = choose(&auto, 99, None, &[Backend::Wgpu]);
    assert_eq!(choice, on(Backend::Cpu));
    // No driver starts for a small batch.
    assert_eq!(asked, []);
    // This is no fallback, so it is no error either.
    let strict = settings(BackendChoice::Auto, Some(Fallback::Error));
    assert_eq!(choose(&strict, 99, None, &[]).0, on(Backend::Cpu));
}

#[test]
fn a_named_backend_is_the_only_candidate() {
    for backend in [Backend::Wgpu, Backend::Cuda, Backend::Rocm] {
        let named = settings(BackendChoice::Named(backend), None);
        // The smallest batch counts only for `auto`.
        assert_eq!(
            choose(&named, 1, None, &[backend]),
            (on(backend), vec![backend])
        );
        let others: Vec<_> = [Backend::Wgpu, Backend::Cuda, Backend::Rocm]
            .into_iter()
            .filter(|other| *other != backend)
            .collect();
        let (choice, asked) = choose(&named, 1, None, &others);
        let reason = Unavailable::NoDevice.into();
        assert_eq!(choice, Err(ComputeError { backend, reason }));
        assert_eq!(asked, [backend]);
    }
}

#[test]
fn the_cpu_needs_no_device() {
    for fallback in [None, Some(Fallback::Cpu), Some(Fallback::Error)] {
        let named = settings(BackendChoice::Named(Backend::Cpu), fallback);
        let result = choose(&named, 1_000, Some(NO_KERNEL), &[Backend::Cuda]);
        assert_eq!(result, (on(Backend::Cpu), vec![]));
    }
}

#[test]
fn an_operation_without_a_kernel() {
    let wgpu = BackendChoice::Named(Backend::Wgpu);
    let error = Err(ComputeError {
        backend: Backend::Wgpu,
        reason: NO_KERNEL,
    });
    for (backend, fallback, expected) in [
        (BackendChoice::Auto, None, on_cpu_because(NO_KERNEL)),
        (
            BackendChoice::Auto,
            Some(Fallback::Cpu),
            on_cpu_because(NO_KERNEL),
        ),
        (BackendChoice::Auto, Some(Fallback::Error), error.clone()),
        (wgpu, None, error.clone()),
        (wgpu, Some(Fallback::Cpu), on_cpu_because(NO_KERNEL)),
        (wgpu, Some(Fallback::Error), error),
    ] {
        let settings = settings(backend, fallback);
        let (choice, asked) = choose(&settings, 1_000, Some(NO_KERNEL), &[Backend::Wgpu]);
        assert_eq!(choice, expected, "{backend:?} {fallback:?}");
        assert_eq!(asked, [], "no driver starts for nothing");
    }
}

#[test]
fn a_device_that_fails_in_the_middle() {
    let reason = FallbackReason::DeviceFailed {
        problem: "lost".to_owned(),
    };
    let auto = settings(BackendChoice::Auto, None);
    let choice = fall_back(&auto, Backend::Cuda, reason.clone());
    assert_eq!(choice, on_cpu_because(reason.clone()));
    let named = settings(BackendChoice::Named(Backend::Cuda), None);
    let expected = ComputeError {
        backend: Backend::Cuda,
        reason: reason.clone(),
    };
    assert_eq!(fall_back(&named, Backend::Cuda, reason), Err(expected));
}

/// A library without GPUs did not fall back from anything, unless a GPU was asked for.
#[test]
fn a_library_without_gpus() {
    let availability = |_| Err(Unavailable::NotCompiled);
    let facts = BatchFacts {
        points: 1_000,
        obstacle: None,
    };
    let choose = |settings: &ComputeSettings| choose_backend(settings, &facts, &availability);
    assert_eq!(
        choose(&settings(BackendChoice::Auto, None)),
        on(Backend::Cpu)
    );
    let reason = FallbackReason::from(Unavailable::NotCompiled);
    for backend in [BackendChoice::Auto, BackendChoice::Named(Backend::Wgpu)] {
        let strict = settings(backend, Some(Fallback::Error));
        let error = choose(&strict).unwrap_err();
        assert_eq!(
            (error.backend, error.reason),
            (Backend::Wgpu, reason.clone())
        );
    }
    let named = settings(BackendChoice::Named(Backend::Wgpu), Some(Fallback::Cpu));
    assert_eq!(choose(&named), on_cpu_because(reason));
}

/// The reason names the problem of a backend that is compiled in.
#[test]
fn the_most_useful_reason() {
    let availability = |backend| {
        Err(match backend {
            Backend::Rocm => Unavailable::NoDoublePrecision,
            _ => Unavailable::NotCompiled,
        })
    };
    let facts = BatchFacts {
        points: 1_000,
        obstacle: None,
    };
    let auto = settings(BackendChoice::Auto, None);
    let choice = choose_backend(&auto, &facts, &availability);
    assert_eq!(
        choice,
        on_cpu_because(Unavailable::NoDoublePrecision.into())
    );
}

/// The CPU gives the same result with any number of threads, and errors in order.
#[test]
fn threads_do_not_change_results() {
    let transform = |point: Coord| {
        if point.x % 1_000.0 == 7.0 {
            Err(TransformError::OutsideDomain)
        } else {
            Ok(Coord::from_xy(point.x * 1.1, point.y))
        }
    };
    let program = || -> Result<Program, FallbackReason> { panic!("no GPU was asked for") };
    let input: Vec<_> = (0..50_001)
        .map(|x| Coord::from_xy(f64::from(x), 1.0))
        .collect();
    let mut expected = None;
    for cpu_threads in [Some(1), Some(3), None] {
        let engine = Engine::new(ComputeSettings {
            backend: BackendChoice::Named(Backend::Cpu),
            cpu_threads,
            ..ComputeSettings::default()
        });
        let mut points = input.clone();
        let (report, failures) = engine.run(&mut points, &program, &transform).unwrap();
        assert_eq!((report.backend, report.fallback), (Backend::Cpu, None));
        assert_eq!(failures.len(), 50);
        assert!(
            failures
                .iter()
                .enumerate()
                .all(|(i, f)| f.0 == i * 1_000 + 7)
        );
        assert_eq!(points[7], Coord::ERROR);
        let expected = expected.get_or_insert_with(|| points.clone());
        assert_eq!(points, *expected);
    }
}

#[test]
fn defaults_and_variables() {
    let mut settings = ComputeSettings::default();
    assert_eq!(settings.backend, BackendChoice::Auto);
    assert_eq!(settings.precision, Precision::Strict);
    for (name, value) in [
        ("PROJRS_COMPUTE_BACKEND", "rocm"),
        ("PROJRS_COMPUTE_DEVICE", "2"),
        ("PROJRS_COMPUTE_FALLBACK", "cpu"),
        ("PROJRS_COMPUTE_MIN_POINTS", "0"),
        ("PROJRS_COMPUTE_PRECISION", "reduced"),
        ("PROJRS_CPU_THREADS", "3"),
        ("PROJRS_UNKNOWN", "?"),
    ] {
        settings.set_variable(name, value).unwrap();
    }
    let expected = ComputeSettings {
        backend: BackendChoice::Named(Backend::Rocm),
        device: 2,
        fallback: Some(Fallback::Cpu),
        min_points: 0,
        precision: Precision::Reduced,
        cpu_threads: Some(3),
    };
    assert_eq!(settings, expected);
    for (name, value) in [
        ("PROJRS_COMPUTE_BACKEND", "CUDA"),
        ("PROJRS_COMPUTE_DEVICE", "-1"),
        ("PROJRS_COMPUTE_FALLBACK", "gpu"),
        ("PROJRS_COMPUTE_MIN_POINTS", "1e6"),
        ("PROJRS_COMPUTE_PRECISION", "f64"),
        ("PROJRS_CPU_THREADS", "0"),
    ] {
        let error = settings.set_variable(name, value).unwrap_err();
        assert_eq!((error.variable, &*error.value), (name, value));
        assert_eq!(settings, expected, "a wrong value changes nothing");
    }
}
