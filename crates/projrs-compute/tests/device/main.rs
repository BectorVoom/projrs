//! Kernels against the Rust code for the CPU, on every device of this machine.

#![cfg(feature = "gpu")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod functions;
mod grids;
mod programs;

use projrs_compute::{Device, DeviceKind, Devices, Unavailable};
use projrs_core::compute_settings::{Backend, BackendChoice, ComputeSettings};

/// All devices with f64. Fails if there is none, because nothing would be tested.
fn devices() -> Vec<Device> {
    let shared = Devices::default();
    let mut found = Vec::new();
    for backend in [Backend::Wgpu, Backend::Cuda, Backend::Rocm] {
        for device in 0.. {
            let settings = ComputeSettings {
                // `Auto` would leave out software, such as lavapipe.
                backend: BackendChoice::Named(backend),
                device,
                ..ComputeSettings::default()
            };
            match shared.get(backend, &settings) {
                Ok(device) => found.push(device),
                Err(Unavailable::NoDoublePrecision) => {}
                Err(Unavailable::WrongResults) => panic!("{backend:?} {device} changes numbers"),
                Err(_) => break,
            }
        }
    }
    assert!(!found.is_empty(), "no device with f64");
    found
}

/// Numbers that look random, from 0 to 1.
fn fractions(seed: u64) -> impl Iterator<Item = f64> {
    let mut state = seed;
    std::iter::repeat_with(move || {
        // SplitMix64.
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    })
}

/// `auto` takes only devices that are likely to be faster than the CPU. A user who names
/// the backend gets all of them.
#[test]
fn auto_leaves_out_slow_devices() {
    for device in devices() {
        let info = device.info();
        let settings = ComputeSettings {
            device: info.index,
            ..ComputeSettings::default()
        };
        let expected = match info.kind {
            DeviceKind::Integrated => Some(Unavailable::Integrated),
            DeviceKind::Software => Some(Unavailable::Software),
            _ => None,
        };
        let result = Devices::default().get(info.backend, &settings);
        assert_eq!(result.err(), expected, "{info:?}");
    }
}
