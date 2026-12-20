use cortex_m::asm;

/// Verify FPU is enabled and active
pub fn validate_fpu() -> bool {
    unsafe {
        // Read CPACR (Coprocessor Access Control Register)
        const CPACR: u32 = 0xE000ED88;
        let cpacr = core::ptr::read_volatile(CPACR as *const u32);

        // Check CP10 and CP11 (FPU) bits [21:20] and [23:22]
        // Should be 0b11 (full access) for both
        let cp10 = (cpacr >> 20) & 0x3;
        let cp11 = (cpacr >> 22) & 0x3;

        asm::dmb();

        cp10 == 0x3 && cp11 == 0x3
    }
}
