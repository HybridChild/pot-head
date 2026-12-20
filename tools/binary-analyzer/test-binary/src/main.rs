#![no_std]
#![no_main]

use core::panic::PanicInfo;
use pot_head::*;

// Static ROM configuration
// Exercises all major code paths to prevent dead code elimination. Neither the bottom of the output range nor the snap zone's target is 0.0, which would let LLVM drop a soft-float add or subtract.
static CONFIG: Config<f32> = Config::new(
    Input::new(0, 4095).slack(0.02),
    Output::f32(-60.0, 6.0)
        .logarithmic()
        .snap_zones(&[SnapZone::new(-27.0, 1.32)]),
);

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

// Entry point that actually uses PotHead to measure code size
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let mut pot = PotHead::new(&CONFIG);
    // A preset load, which also releases the pot: one that is never released never waits for a grab, which would let LLVM drop the grabbing code. The volatile value keeps LLVM from working out the clamping at compile time.
    pot.set_output(unsafe { core::ptr::read_volatile(&raw const PRESET) });

    // Volatile input and output keep LLVM from folding the pipeline away, and the loop links the comparison with the previous output.
    loop {
        unsafe {
            let input = core::ptr::read_volatile(&raw const INPUT);
            core::ptr::write_volatile(&raw mut OUTPUT, pot.process(input));
        }
    }
}

// Static mutable for output storage (prevents DCE)
static mut OUTPUT: Option<f32> = None;
static INPUT: u16 = 2048;
static PRESET: f32 = -12.0;
