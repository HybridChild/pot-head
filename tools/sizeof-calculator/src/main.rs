use pot_head::*;
use std::mem::size_of;

fn main() {
    println!("# pot-head sizeof Report\n");
    println!(
        "**Generated:** {}\n",
        chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
    );
    println!(
        "**Platform:** {} ({})\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    component_sizes();
    common_configs();
}

fn component_sizes() {
    println!("## Component Sizes\n");
    println!("| Type | Size (bytes) |");
    println!("|------|--------------|");

    // Config sizes for common type combinations
    println!("| Config<u16, f32> | {} |", size_of::<Config<u16, f32>>());
    println!("| Config<u16, u16> | {} |", size_of::<Config<u16, u16>>());
    println!("| Config<u8, f32> | {} |", size_of::<Config<u8, f32>>());

    // PotHead sizes (a reference to its Config plus its runtime state)
    println!("| PotHead<u16, f32> | {} |", size_of::<PotHead<u16, f32>>());
    println!("| PotHead<u16, u16> | {} |", size_of::<PotHead<u16, u16>>());
    println!("| PotHead<u8, f32> | {} |", size_of::<PotHead<u8, f32>>());
    println!();
}

fn common_configs() {
    println!("## Common Embedded Configurations\n");
    println!("Real-world usage scenarios:\n");
    println!("| Use Case | Type Combo | Est. Total RAM |");
    println!("|----------|------------|----------------|");

    let base_pothead = size_of::<PotHead<u16, f32>>();

    println!("| Simple volume knob | u16→f32 | ~{} bytes |", base_pothead);
    println!(
        "| Audio taper control | u16→f32 | ~{} bytes |",
        base_pothead
    );
    println!(
        "| Integer scaler | u16→u16 | ~{} bytes |",
        size_of::<PotHead<u16, u16>>()
    );

    println!(
        "| Synth parameter (w/ grab mode) | u16→f32 | ~{} bytes |",
        base_pothead
    );

    println!();
    println!("## Summary\n");

    println!(
        "- **Runtime state**: ~{} bytes per pot, whatever its type parameters and stages",
        base_pothead
    );
}
