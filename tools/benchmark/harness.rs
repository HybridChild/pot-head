//! The measurement both platforms run. Each crate sets up its chip, prints its platform and calls [`run`].

use cortex_m::asm;
use pot_head::PotHead;
use rtt_target::rprintln;

mod scenarios;
use scenarios::*;

/// Measures every scenario and prints the results table.
///
/// `timer_base` is the address of the chip's 1 MHz timer, and `cpu_hz` the clock the cores run at.
pub fn run(timer_base: u32, cpu_hz: u32) {
    rprintln!("PotHead::process() Performance");
    rprintln!("-----------------------------");
    rprintln!("");
    rprintln!("Scenario              Cycles      µs");
    rprintln!("==================  ========  ======");

    let measurement = Measurement::new(Timer { base: timer_base }, cpu_hz);

    run_benchmark(&measurement, "Baseline", bench_baseline);
    run_benchmark(&measurement, "With Log Curve", bench_with_log_curve);
    run_benchmark(&measurement, "Full Featured", bench_full_featured);
    run_benchmark(&measurement, "u16→u16", bench_u16_to_u16);

    rprintln!("");
    rprintln!("Benchmark complete.");
}

/// The 1 MHz timer, which the RP2040 and RP2350 lay out alike at different addresses.
/// Setting up the clocks starts it.
struct Timer {
    base: u32,
}

impl Timer {
    const TIMELR_OFFSET: u32 = 0x28;
    const TIMEHR_OFFSET: u32 = 0x24;

    /// Read current timer value (64-bit at 1 MHz)
    #[inline(never)]
    fn read(&self) -> u64 {
        unsafe {
            loop {
                let high1 =
                    core::ptr::read_volatile((self.base + Self::TIMEHR_OFFSET) as *const u32);
                let low = core::ptr::read_volatile((self.base + Self::TIMELR_OFFSET) as *const u32);
                let high2 =
                    core::ptr::read_volatile((self.base + Self::TIMEHR_OFFSET) as *const u32);

                // Check if high word wrapped during read
                if high1 == high2 {
                    asm::dmb();
                    return ((high1 as u64) << 32) | (low as u64);
                }
            }
        }
    }
}

/// Benchmark measurement helper
struct Measurement {
    timer: Timer,
    cycles_per_micro: u64,
    warmup_iterations: u32,
    measure_iterations: u32,
}

impl Measurement {
    const fn new(timer: Timer, cpu_hz: u32) -> Self {
        Self {
            timer,
            cycles_per_micro: (cpu_hz / 1_000_000) as u64,
            warmup_iterations: 100,
            measure_iterations: 1000,
        }
    }

    /// Run benchmark with warmup and return average cycles
    #[inline(never)]
    fn measure<F>(&self, mut f: F) -> BenchResult
    where
        F: FnMut(),
    {
        // Warmup
        for _ in 0..self.warmup_iterations {
            f();
            asm::dmb();
        }

        // Measure
        let start = self.timer.read();
        asm::dmb();

        for _ in 0..self.measure_iterations {
            f();
            asm::dmb();
        }

        asm::dmb();
        let end = self.timer.read();

        let total_micros = end - start;
        let total_cycles = total_micros * self.cycles_per_micro;
        let avg_cycles = total_cycles / (self.measure_iterations as u64);
        let avg_micros = total_micros as f32 / self.measure_iterations as f32;

        BenchResult {
            avg_cycles,
            avg_micros,
        }
    }
}

struct BenchResult {
    avg_cycles: u64,
    avg_micros: f32,
}

#[inline(never)]
fn run_benchmark<F>(measurement: &Measurement, name: &str, f: F)
where
    F: FnMut(),
{
    let result = measurement.measure(f);

    rprintln!(
        "{:<18}  {:>8}  {:>6.2}",
        name,
        result.avg_cycles,
        result.avg_micros
    );
}

// Benchmark functions with #[inline(never)] to prevent optimization

#[inline(never)]
fn bench_baseline() {
    static mut POT: Option<PotHead<f32>> = None;

    unsafe {
        let pot_ptr = core::ptr::addr_of_mut!(POT);
        if (*pot_ptr).is_none() {
            *pot_ptr = Some(PotHead::new(&BASELINE));
        }

        let input = next_input();
        let output = (*pot_ptr).as_mut().unwrap().process(input);
        core::ptr::write_volatile(&raw mut OUTPUT_F32, output);
    }
}

#[inline(never)]
fn bench_with_log_curve() {
    static mut POT: Option<PotHead<f32>> = None;

    unsafe {
        let pot_ptr = core::ptr::addr_of_mut!(POT);
        if (*pot_ptr).is_none() {
            *pot_ptr = Some(PotHead::new(&WITH_LOG_CURVE));
        }

        let input = next_input();
        let output = (*pot_ptr).as_mut().unwrap().process(input);
        core::ptr::write_volatile(&raw mut OUTPUT_F32, output);
    }
}

#[inline(never)]
fn bench_full_featured() {
    static mut POT: Option<PotHead<f32>> = None;

    unsafe {
        let pot_ptr = core::ptr::addr_of_mut!(POT);
        if (*pot_ptr).is_none() {
            let mut pot = PotHead::new(&FULL_FEATURED);
            // Setting the output keeps the compiler from dropping the grabbing code. It leaves the pot holding 0.0,
            // which the measured readings never reach, so this reading grabs it: otherwise every call would measure a held output.
            pot.set_output(0.0);
            pot.process(0);
            *pot_ptr = Some(pot);
        }

        let input = next_input();
        let output = (*pot_ptr).as_mut().unwrap().process(input);
        core::ptr::write_volatile(&raw mut OUTPUT_F32, output);
    }
}

#[inline(never)]
fn bench_u16_to_u16() {
    static mut POT: Option<PotHead<u16>> = None;

    unsafe {
        let pot_ptr = core::ptr::addr_of_mut!(POT);
        if (*pot_ptr).is_none() {
            *pot_ptr = Some(PotHead::new(&U16_TO_U16));
        }

        let input = next_input();
        let output = (*pot_ptr).as_mut().unwrap().process(input);
        core::ptr::write_volatile(&raw mut OUTPUT_U16, output);
    }
}

// Black box outputs to prevent dead code elimination
static mut OUTPUT_F32: Option<f32> = None;
static mut OUTPUT_U16: Option<u16> = None;

/// Cycles through three readings, so every call changes the output and runs the whole of `process()`, the denormalize included.
/// A reading that the change threshold holds stops before the curve.
#[inline(always)]
fn next_input() -> u16 {
    static mut STEP: u8 = 0;

    unsafe {
        let step = core::ptr::read_volatile(&raw const STEP);
        core::ptr::write_volatile(&raw mut STEP, if step == 2 { 0 } else { step + 1 });
        1024 + 1024 * step as u16
    }
}
