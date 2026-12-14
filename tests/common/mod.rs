//! Helpers shared by the integration tests.

/// Assert that an `f32` output is within one step of the pipeline's 1/32768 resolution of `expected`.
#[track_caller]
pub fn assert_near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= 1.0 / 32768.0,
        "expected {expected} within 1/32768, got {actual}"
    );
}
