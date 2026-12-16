#![no_std]
#![no_main]

use core::panic::PanicInfo;
use pot_head::*;

// Static ROM configuration
// Exercises all major code paths to prevent dead code elimination
static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    .logarithmic()
    .change_threshold(0.01)
    .snap_zones(&[SnapZone::new(0.5, 0.02, SnapZoneType::Snap)])
    .grab_mode(GrabMode::Pickup);

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

// Entry point that actually uses PotHead to measure code size
#[unsafe(no_mangle)]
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
