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

    // Exercise update path with volatile operations
    // to prevent LLVM from optimizing away the entire logic
    let input = unsafe { core::ptr::read_volatile(&2048u16) };
    let output = pot.process(input);

    // Store result to prevent optimization
    unsafe {
        core::ptr::write_volatile(&mut OUTPUT as *mut f32, output);
    }

    loop {}
}

// Static mutable for output storage (prevents DCE)
static mut OUTPUT: f32 = 0.0;
