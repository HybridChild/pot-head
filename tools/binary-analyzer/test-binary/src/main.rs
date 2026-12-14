#![no_std]
#![no_main]

use core::panic::PanicInfo;
use pot_head::*;

// Static ROM configuration
// Exercises all major code paths to prevent dead code elimination
const STAGES: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    .ema(0.3)
    .logarithmic()
    .change_threshold(0.01)
    .snap_zones(&[SnapZone::new(0.5, 0.02, SnapZoneType::Snap)]);

#[cfg(feature = "grab-mode")]
static CONFIG: Config<u16, f32> = STAGES.grab_mode(GrabMode::Pickup);

#[cfg(not(feature = "grab-mode"))]
static CONFIG: Config<u16, f32> = STAGES;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

// Entry point that actually uses PotHead to measure code size
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let mut pot = PotHead::new(&CONFIG);

    // Volatile input and output keep LLVM from folding the pipeline away, and the loop links both the first call and the comparison with the previous output.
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
