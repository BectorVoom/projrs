//! Running a property.

use std::fmt::Debug;

use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseResult, TestRng, TestRunner};

/// The number of cases in the normal test run.
const CASES: u32 = 256;

/// Checks a property. The environment variable `PROPTEST_CASES` asks for that
/// many new random cases. Without it, the cases are the same in every run.
pub fn check<T: Debug>(strategy: impl Strategy<Value = T>, test: impl Fn(T) -> TestCaseResult) {
    let asked = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|text| text.parse().ok());
    let config = Config {
        cases: asked.unwrap_or(CASES),
        failure_persistence: None,
        // The generators filter, and a large run filters often.
        max_local_rejects: u32::MAX,
        max_global_rejects: u32::MAX,
        ..Config::default()
    };
    let mut runner = if asked.is_some() {
        TestRunner::new(config)
    } else {
        let rng = TestRng::deterministic_rng(config.rng_algorithm);
        TestRunner::new_with_rng(config, rng)
    };
    if let Err(failure) = runner.run(&strategy, test) {
        panic!("{failure}");
    }
}
