//! Helpers shared by the integration tests. Each test file uses only some of them.
#![allow(dead_code)]

use pot_head::{OutputType, PotHead};

/// Assert that an `f32` output is within one step of the pipeline's 1/32768 resolution of `expected`.
#[track_caller]
pub fn assert_near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= 1.0 / 32768.0,
        "expected {expected} within 1/32768, got {actual}"
    );
}

/// Process `reading` and return the pot's output, whether or not it changed, for a test about the value rather than its reporting.
pub fn output_after<TOut: OutputType>(pot: &mut PotHead<TOut>, reading: impl Into<i32>) -> TOut {
    pot.process(reading);
    pot.output()
}
