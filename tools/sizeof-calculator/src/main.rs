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
    println!("**Features:** {} ({})\n", build_name(), enabled_features());

    component_sizes();
    feature_comparison();
    common_configs();
}

/// The pot-head features this build enables, as Cargo names them.
fn enabled_features() -> &'static str {
    if cfg!(feature = "grab-mode") {
        "grab-mode"
    } else {
        "none"
    }
}

/// The named feature set this build matches, from the breakdown in `feature_comparison`.
fn build_name() -> &'static str {
    if cfg!(feature = "grab-mode") {
        "default"
    } else {
        "minimal"
    }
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

fn feature_comparison() {
    println!("## Feature Flag Impact\n");
    println!("Config and PotHead sizes for the features this build enables:\n");

    println!("| Features | Config<u16,f32> | PotHead<u16,f32> |");
    println!("|----------|-----------------|------------------|");

    let config_size = size_of::<Config<u16, f32>>();
    let pothead_size = size_of::<PotHead<u16, f32>>();

    println!(
        "| {} (current build) | {} | {} |",
        build_name(),
        config_size,
        pothead_size
    );

    println!();
    println!("**Feature breakdown:**");
    println!("- `minimal`: No features (--no-default-features)");
    println!("- `default`: grab-mode");
    println!();
    println!("To measure the minimal set, run `cargo run --release --no-default-features`.\n");
}

fn common_configs() {
    println!("## Common Embedded Configurations\n");
    println!("Real-world usage scenarios:\n");
    println!("| Use Case | Type Combo | Features Needed | Est. Total RAM |");
    println!("|----------|------------|-----------------|----------------|");

    let base_pothead = size_of::<PotHead<u16, f32>>();

    println!(
        "| Simple volume knob | u16→f32 | minimal | ~{} bytes |",
        base_pothead
    );
    println!(
        "| Audio taper control | u16→f32 | minimal | ~{} bytes |",
        base_pothead
    );
    println!(
        "| Integer scaler | u16→u16 | minimal | ~{} bytes |",
        size_of::<PotHead<u16, u16>>()
    );

    #[cfg(feature = "grab-mode")]
    println!(
        "| Synth parameter (w/ pickup) | u16→f32 | default | ~{} bytes |",
        base_pothead
    );

    println!();
    println!("## Summary\n");

    println!(
        "- **Runtime state**: ~{} bytes per pot, whatever its type parameters and stages",
        base_pothead
    );
    println!();
    println!("All sizes are for the features this build enables, listed above.");
}
