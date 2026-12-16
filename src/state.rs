/// A pot's runtime state. Every value is in Q15.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    /// The knob's position after the change threshold, which moves it only when the curve's output differs from it by more than the threshold or is an end of the range.
    pub held: u16,

    /// The last output, which the next output is compared with. With grab mode it is also the parameter's virtual value, held until the knob grabs it.
    pub last_output: u16,

    /// Whether `process()` has run, so that its first output is always reported.
    pub has_output: bool,

    /// Grab mode: whether the knob controls the parameter.
    pub grabbed: bool,

    /// Grab mode: the value last compared with the virtual value, to detect a crossing.
    pub last_physical: u16,

    /// Grab mode: whether `last_physical` holds a reading since the last release.
    pub has_last_physical: bool,
}

impl State {
    /// The state of a pot that has processed nothing.
    pub const fn new() -> Self {
        Self {
            held: 0,
            last_output: 0,
            has_output: false,
            grabbed: false,
            last_physical: 0,
            has_last_physical: false,
        }
    }
}
