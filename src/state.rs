/// A pot's runtime state. Every value is in Q15.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    /// The knob's position after the change threshold, which moves it only when the curve's output differs from it by more than the threshold or is an end of the range.
    pub held: u16,

    /// The last output, which the next output is compared with. With grab mode it is also the parameter's virtual value, held until the knob grabs it.
    pub last_output: u16,

    /// Whether `process()` has run, so that its first output is always reported.
    pub has_output: bool,

    /// Grab mode: whether the knob controls the parameter and, if not, where it was last seen.
    pub grab: Grab,
}

impl State {
    /// The state of a pot that has processed nothing.
    pub const fn new() -> Self {
        Self {
            held: 0,
            last_output: 0,
            has_output: false,
            grab: Grab::Released,
        }
    }
}

/// Whether the knob has grabbed the parameter. While it has not, this records the side of the virtual value the knob is on, which is enough to detect a crossing because the virtual value changes only with a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Grab {
    /// No reading since the release, so the knob's side is unknown.
    Released,
    /// The last reading was below the virtual value.
    Below,
    /// The last reading was above the virtual value.
    Above,
    /// The knob controls the parameter.
    Grabbed,
}
