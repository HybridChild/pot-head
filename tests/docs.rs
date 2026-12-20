//! Compiles every `rust` block of `README.md` and `docs/FEATURES.md`. The blocks leave out what a reader can fill in, such as the function that reads the ADC, so each is compiled as the body of a function in a crate that supplies those names.

use std::{env, fs, path::Path, process::Command};

/// The functions, types and variables the blocks use without defining them. A block that defines one of them shadows it.
const PRELUDE: &str = r#"
#![allow(unused)]
use pot_head::*;

const NUM_BANDS: usize = 3;
static BAND: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0));

fn read_adc() -> u16 { 0 }
fn set_audio_gain(gain: f32) {}
fn set_volume(level: f32) {}
fn apply_eq_gain(band: usize, gain: f32) {}

enum Color { Yellow, Gray }
struct Display;
impl Display {
    fn show_bar(&self, value: f32, color: Color) {}
    fn show_ghost_bar(&self, value: f32, color: Color) {}
}
"#;

const VARIABLES: &str = "
    let (adc_value, raw_adc) = (0u16, 0u16);
    let mut pot = PotHead::new(&BAND);
    let mut pots = [const { PotHead::new(&BAND) }; NUM_BANDS];
    let preset = [0.0f32; NUM_BANDS];
    let mut on = false;
    let display = Display;
";

/// The contents of the `rust` blocks in `markdown`, each with the line it starts on.
fn rust_blocks(markdown: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut lines = markdown.lines().enumerate();
    while let Some((number, line)) = lines.next() {
        if line == "```rust" {
            let body: Vec<_> = lines
                .by_ref()
                .map(|(_, line)| line)
                .take_while(|line| *line != "```")
                .collect();
            blocks.push((number + 2, body.join("\n")));
        }
    }
    blocks
}

#[test]
fn every_rust_block_compiles() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut source = PRELUDE.to_string();
    for (file, name) in [("README.md", "readme"), ("docs/FEATURES.md", "features")] {
        let blocks = rust_blocks(&fs::read_to_string(root.join(file)).unwrap());
        assert!(!blocks.is_empty(), "no rust blocks in {file}");
        for (line, block) in blocks {
            // A block that starts with a method call shows one step of building a `Config`.
            let start = if block.starts_with('.') {
                "Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))\n"
            } else {
                ""
            };
            source += &format!("\nfn {name}_line_{line}() {{{VARIABLES}{start}{block}\n;}}\n");
        }
    }

    let package = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("lib.rs"), source).unwrap();
    fs::write(
        package.join("Cargo.toml"),
        format!(
            "[package]\nname = \"docs\"\nedition = \"2024\"\n\n[lib]\npath = \"lib.rs\"\n\n[dependencies]\npot-head = {{ path = {root:?} }}\n\n[workspace]\n"
        ),
    )
    .unwrap();

    let output = Command::new(env::var_os("CARGO").unwrap())
        .args(["check", "--quiet", "--offline", "--target-dir"])
        .arg(package.join("target"))
        .current_dir(&package)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "a block does not compile; its function is named after the line it starts on\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
