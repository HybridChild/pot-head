//! Q15 fixed point: the normalized value inside the pipeline.
//!
//! A `u16` where `ONE` (`0x8000`) is 1.0. 1.0 is exact and a power of two, so a product of two normalized values fits a `u32` and denormalizing is a multiply and a shift.

/// 1.0 in Q15.
pub(crate) const ONE: u16 = 0x8000;
