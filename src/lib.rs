//! Turns raw potentiometer readings into clean output values, for `no_std` targets with and without an FPU.
//!
//! A [`PotHead`] is one pot. [`PotHead::process`] takes a reading and runs it through a fixed pipeline: normalize → filter → curve → hysteresis → snap zones → grab mode → denormalize. Its settings live in a [`Config`], a `&'static` value in flash that any number of pots can share. The library does no I/O: the application reads the ADC and passes the reading in.
//!
//! ```
//! use pot_head::{Config, HysteresisMode, NoiseFilter, PotHead, ResponseCurve};
//! # #[cfg(feature = "grab-mode")]
//! # use pot_head::GrabMode;
//!
//! static VOLUME: Config<u16, f32> = Config {
//!     input_min: 0,
//!     input_max: 4095,
//!     output_min: 0.0,
//!     output_max: 100.0,
//!     hysteresis: HysteresisMode::ChangeThreshold { threshold: 0.01 },
//!     curve: ResponseCurve::Linear,
//!     filter: NoiseFilter::ExponentialMovingAverage { alpha: 0.3 },
//!     snap_zones: &[],
//! #   #[cfg(feature = "grab-mode")]
//!     grab_mode: GrabMode::None,
//! };
//!
//! let mut pot = PotHead::new(&VOLUME)?;
//! let volume: f32 = pot.process(2048);
//! # Ok::<(), pot_head::ConfigError>(())
//! ```
//!
//! | Feature | Default | Enables |
//! |---------|---------|---------|
//! | `std-math` | yes | `ResponseCurve::Logarithmic`, through `libm` |
//! | `grab-mode` | yes | `Config::grab_mode`, `GrabMode` and the `PotHead` grab-mode methods |
//! | `moving-average` | no | `NoiseFilter::MovingAverage` |

#![no_std]
#![warn(missing_docs)]

mod config;
mod curves;
mod filters;
mod hysteresis;
mod pothead;
mod snap_zones;
mod state;

#[cfg(feature = "grab-mode")]
mod grab_mode;

pub use config::{Config, ConfigError};
pub use curves::ResponseCurve;
pub use filters::NoiseFilter;
pub use hysteresis::HysteresisMode;
pub use pothead::PotHead;
pub use snap_zones::{SnapZone, SnapZoneType};

#[cfg(feature = "grab-mode")]
pub use grab_mode::GrabMode;
