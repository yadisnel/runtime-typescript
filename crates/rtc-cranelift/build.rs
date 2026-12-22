//! Generates the instruction builders, the settings, the x86-64 encoders and the instruction selection of Cranelift.

use std::path::Path;

fn main() {
    let variable =
        |name: &str| std::env::var(name).unwrap_or_else(|error| panic!("{name}: {error}"));
    let (crate_dir, out_dir) = (variable("CARGO_MANIFEST_DIR"), variable("OUT_DIR"));
    let read = rtc_cranelift_gen::build::generate(
        Path::new(&crate_dir),
        Path::new(&out_dir),
        cfg!(debug_assertions),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    println!("cargo:rerun-if-changed=build.rs");
    for file in read {
        println!("cargo:rerun-if-changed={}", file.display());
    }
}
