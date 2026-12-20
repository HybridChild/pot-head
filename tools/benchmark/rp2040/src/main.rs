#![no_std]
#![no_main]

#[path = "../../harness.rs"]
mod harness;

use panic_halt as _;
use rp_pico::entry;
use rp_pico::hal::{self, Clock, pac};
use rtt_target::{rprintln, rtt_init_print};

const TIMER_BASE: u32 = 0x40054000;

#[entry]
fn main() -> ! {
    // Initialize RTT for debug output
    rtt_init_print!();

    // Initialize hardware
    let mut pac = pac::Peripherals::take().unwrap();

    let mut watchdog = hal::watchdog::Watchdog::new(pac.WATCHDOG);
    let clocks = hal::clocks::init_clocks_and_plls(
        rp_pico::XOSC_CRYSTAL_FREQ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    let cpu_freq_hz = clocks.system_clock.freq().to_Hz();

    rprintln!("");
    rprintln!("pot-head Hardware Benchmark");
    rprintln!("===========================");
    rprintln!("");
    rprintln!("Platform: RP2040 (Cortex-M0+)");
    rprintln!(
        "CPU: {} MHz, FPU: None (soft-float)",
        cpu_freq_hz / 1_000_000
    );
    rprintln!("Target: thumbv6m-none-eabi");
    rprintln!("");

    harness::run(TIMER_BASE, cpu_freq_hz);

    loop {
        cortex_m::asm::wfi();
    }
}
