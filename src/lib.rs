//! Turns raw potentiometer readings into clean output values, for `no_std` targets with and without an FPU.
//!
//! A [`PotHead`] is one pot. [`PotHead::process`] takes a reading, runs it through a [fixed pipeline](https://github.com/HybridChild/pot-head/blob/main/docs/DESIGN.md#the-pipeline), and returns the output when it changed. Its settings live in a [`Config`], a `&'static` value in flash that any number of pots can share. The library does no I/O: the application reads the ADC and passes the reading in.
//!
//! ```
//! use pot_head::{Config, Input, Output, PotHead};
//!
//! static VOLUME: Config<f32> = Config::new(
//!     Input::new(0, 4095).slack(0.02),
//!     Output::f32(0.0, 100.0),
//! );
//!
//! let mut pot = PotHead::new(&VOLUME);
//! if let Some(volume) = pot.process(2048) {
//!     // Act on the new volume.
//! }
//! let volume: f32 = pot.output();
//! ```
//!
//! Inside the pipeline the value is a fixed-point fraction, so a pot with an integer output does no floating-point arithmetic at run time.

#![no_std]
#![warn(missing_docs)]

mod config;
mod curves;
mod fixed;
mod input;
mod output;
mod pothead;
mod slack;
mod snap_zones;

pub use config::Config;
pub use input::Input;
pub use output::{Output, OutputType};
pub use pothead::PotHead;
pub use snap_zones::SnapZone;
