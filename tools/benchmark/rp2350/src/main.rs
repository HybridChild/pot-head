#![no_std]
#![no_main]

use panic_rtt_target as _;
use rp235x_hal::entry;
use rp235x_hal::{Clock, clocks::init_clocks_and_plls, pac, watchdog::Watchdog};
use rtt_target::{ChannelMode, rprintln};

mod fpu;
#[path = "../../harness.rs"]
mod harness;

use fpu::validate_fpu;

// RP2350 boot block - required for the chip to boot
#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: rp235x_hal::block::ImageDef = rp235x_hal::block::ImageDef::secure_exe();

// Crystal frequency for RP2350 (12 MHz)
const XOSC_CRYSTAL_FREQ: u32 = 12_000_000;

const TIMER_BASE: u32 = 0x400B0000;

#[entry]
fn main() -> ! {
    // Initialize RTT for debug output
    rtt_target::rtt_init_print!(ChannelMode::NoBlockSkip);

    // Initialize hardware
    let mut pac = pac::Peripherals::take().unwrap();

    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let clocks = init_clocks_and_plls(
        XOSC_CRYSTAL_FREQ,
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
    rprintln!("Platform: RP2350 (Cortex-M33F)");
    rprintln!(
        "CPU: {} MHz, FPU: Single-precision (hard-float)",
        cpu_freq_hz / 1_000_000
    );
    rprintln!("Target: thumbv8m.main-none-eabihf");
    rprintln!("FPU Enabled: {}", validate_fpu());
    rprintln!("");

    harness::run(TIMER_BASE, cpu_freq_hz);

    loop {
        cortex_m::asm::wfi();
    }
}
