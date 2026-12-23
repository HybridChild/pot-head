use crate::input::Input;
use crate::output::{Output, OutputType};

/// A pot's configuration, built at compile time and shared by every `PotHead` that borrows it.
///
/// It is the pair of an [`Input`] and an [`Output`], and each stage is a setting of the one it describes: the slack of the `Input`, because it covers the knob's noise, and the curve and the snap zones of the `Output`, because they are chosen for the parameter. Every stage is off until its method is called. Every method is a `const fn` that panics on a broken rule, so a configuration built in a `static` is checked by the compiler and a `PotHead` cannot be given a bad one.
///
/// ```
/// use pot_head::{Config, Input, Output, PotHead, SnapZone};
///
/// static VOLUME: Config<f32> = Config::new(
///     Input::new(0, 4095).slack(0.01),
///     Output::f32(0.0, 1.0).audio_taper().snap_zones(&[SnapZone::new(1.0, 0.02)]),
/// );
///
/// let mut pot = PotHead::new(&VOLUME);
/// assert_eq!(pot.process(4095), Some(1.0));
/// ```
///
/// A broken rule does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(1.0, 0.0));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Config<TOut: OutputType> {
    pub(crate) input: Input,
    pub(crate) output: Output<TOut>,
}

impl<TOut: OutputType> Config<TOut> {
    /// A pot mapping `input` to `output`.
    pub const fn new(input: Input, output: Output<TOut>) -> Self {
        Self { input, output }
    }
}
