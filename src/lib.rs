//! Turns raw potentiometer readings into clean output values, for `no_std` targets with and without an FPU.
//!
//! A [`PotHead`] is one pot. [`PotHead::process`] takes a reading, runs it through a fixed pipeline: normalize → filter → curve → hysteresis → snap zones → grab mode → denormalize, and returns the output when it changed. Its settings live in a [`Config`], a `&'static` value in flash that any number of pots can share. The library does no I/O: the application reads the ADC and passes the reading in.
//!
//! ```
//! use pot_head::{Config, Input, Output, PotHead};
//!
//! static VOLUME: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 100.0))
//!     .ema(0.3)
//!     .change_threshold(0.01);
//!
//! let mut pot = PotHead::new(&VOLUME);
//! if let Some(volume) = pot.process(2048) {
//!     // Act on the new volume.
//! }
//! let volume: f32 = pot.output();
//! ```
//!
//! Inside the pipeline the value is a fixed-point fraction, so a pot with an integer output does no floating-point arithmetic at run time. The configuration is built by `const fn`s that convert its settings to fixed point and reject a broken one at compile time.
//!
//! | Feature | Default | Enables |
//! |---------|---------|---------|
//! | `grab-mode` | yes | `Config::grab_mode`, `GrabMode` and the `PotHead` grab-mode methods |
//! | `moving-average` | no | `Config::moving_average` |

#![no_std]
#![warn(missing_docs)]

mod config;
mod curves;
mod filters;
mod fixed;
mod hysteresis;
mod pothead;
mod range;
mod snap_zones;
mod state;

#[cfg(feature = "grab-mode")]
mod grab_mode;

pub use config::Config;
pub use pothead::PotHead;
pub use range::{Input, Output, OutputType, ReadingType};
pub use snap_zones::{SnapZone, SnapZoneType};

#[cfg(feature = "grab-mode")]
pub use grab_mode::GrabMode;
