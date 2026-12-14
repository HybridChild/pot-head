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
    filter_comparison();
    feature_comparison();
    common_configs();
}

/// The pot-head features this build enables, as Cargo names them.
fn enabled_features() -> String {
    let features: Vec<&str> = [
        (cfg!(feature = "std-math"), "std-math"),
        (cfg!(feature = "grab-mode"), "grab-mode"),
        (cfg!(feature = "moving-average"), "moving-average"),
    ]
    .into_iter()
    .filter_map(|(enabled, name)| enabled.then_some(name))
    .collect();

    if features.is_empty() {
        "none".to_string()
    } else {
        features.join(" + ")
    }
}

/// The named feature set this build matches, from the breakdown in `feature_comparison`.
fn build_name() -> &'static str {
    match (
        cfg!(feature = "std-math"),
        cfg!(feature = "grab-mode"),
        cfg!(feature = "moving-average"),
    ) {
        (true, true, true) => "full",
        (true, true, false) => "default",
        (false, false, false) => "minimal",
        _ => "custom",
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

fn filter_comparison() {
    println!("## Filter Impact on RAM\n");
    println!("| Filter | PotHead<u16, f32, W> Size |");
    println!("|--------|---------------------------|");
    println!("| None or EMA | {} bytes |", size_of::<PotHead<u16, f32>>());

    #[cfg(feature = "moving-average")]
    {
        println!(
            "| MovingAverage, W = 4 | {} bytes |",
            size_of::<PotHead<u16, f32, 4>>()
        );
        println!(
            "| MovingAverage, W = 8 | {} bytes |",
            size_of::<PotHead<u16, f32, 8>>()
        );
        println!(
            "| MovingAverage, W = 16 | {} bytes |",
            size_of::<PotHead<u16, f32, 16>>()
        );
        println!(
            "| MovingAverage, W = 32 | {} bytes |",
            size_of::<PotHead<u16, f32, 32>>()
        );
        println!();
        println!("The moving-average buffer adds 4 bytes per sample of the window `W`.\n");
    }

    #[cfg(not(feature = "moving-average"))]
    {
        println!();
        println!(
            "This build leaves out the `moving-average` feature, so it has no MovingAverage sizes.\n"
        );
    }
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
    println!("- `default`: std-math + grab-mode");
    println!("- `full`: std-math + grab-mode + moving-average");
    println!();
    println!(
        "To measure another set, run the tool with `--no-default-features` and `--features`, as in `cargo run --release --no-default-features --features grab-mode`.\n"
    );
}

fn common_configs() {
    println!("## Common Embedded Configurations\n");
    println!("Real-world usage scenarios:\n");
    println!("| Use Case | Type Combo | Filter | Features Needed | Est. Total RAM |");
    println!("|----------|------------|--------|-----------------|----------------|");

    let base_pothead = size_of::<PotHead<u16, f32>>();

    println!(
        "| Simple volume knob | u16→f32 | EMA | minimal | ~{} bytes |",
        base_pothead
    );
    #[cfg(feature = "std-math")]
    println!(
        "| Audio taper control | u16→f32 | EMA | std-math | ~{} bytes |",
        base_pothead
    );
    println!(
        "| Integer scaler | u16→u16 | None | minimal | ~{} bytes |",
        size_of::<PotHead<u16, u16>>()
    );

    #[cfg(feature = "grab-mode")]
    println!(
        "| Synth parameter (w/ pickup) | u16→f32 | EMA | default | ~{} bytes |",
        base_pothead
    );
    #[cfg(feature = "moving-average")]
    println!(
        "| High-precision w/ MA(16) | u16→f32 | MA(16) | full | ~{} bytes |",
        size_of::<PotHead<u16, f32, 16>>()
    );

    println!();
    println!("## Summary\n");

    println!(
        "- **Smallest pot**: ~{} bytes (u16→u16, no moving average)",
        size_of::<PotHead<u16, u16>>()
    );
    println!(
        "- **Typical pot**: ~{} bytes (u16→f32, EMA filter)",
        size_of::<PotHead<u16, f32>>()
    );
    #[cfg(feature = "moving-average")]
    println!(
        "- **Largest pot measured**: ~{} bytes (u16→f32, MovingAverage with W = 32)",
        size_of::<PotHead<u16, f32, 32>>()
    );
    println!();
    println!("All sizes are for the features this build enables, listed above.");
}
