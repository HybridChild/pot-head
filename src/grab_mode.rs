/// How the knob takes over a parameter whose virtual value differs from the knob's position, such as after a preset change.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum GrabMode {
    /// The knob controls the output at once, so the output may jump.
    #[default]
    None,

    /// The output holds the virtual value until the knob crosses it, from either side, or rests on it.
    Pickup,
}
