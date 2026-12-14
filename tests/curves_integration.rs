//! The builder applies the configured curve. The curve's shape and accuracy are unit-tested in `src/curves.rs`.

mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn a_new_config_is_linear() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    assert_near(output_after(&mut pot, 50), 0.5);
}

#[test]
fn logarithmic_applies_the_audio_taper() {
    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).logarithmic();

    let mut pot = PotHead::new(&CONFIG);

    let taper = (1.5f32.exp() - 1.0) / (3.0f32.exp() - 1.0);
    assert_near(output_after(&mut pot, 50), taper);
}
