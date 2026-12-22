//! What `cranelift-codegen/build.rs` does: writes the generated sources of `rtc-cranelift` to its output directory.

use std::error::Error;
use std::path::{Path, PathBuf};

use crate::isle::codegen::{CodegenOptions, Prefix};
use crate::{assembler, isle, meta};

/// Arms a `match` may have in generated code before it is split into closures, which keeps the frames of a debug build
/// small.
const DEBUG_MATCH_ARMS: usize = 4;

/// Generates every source file of the crate at `crate_dir` into `out_dir` and returns the ISLE files it read.
///
/// # Errors
///
/// When a file cannot be read or written, or an ISLE file has an error.
pub fn generate(
    crate_dir: &Path,
    out_dir: &Path,
    debug: bool,
) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    meta::generate(meta::isa::Isa::all(), out_dir, out_dir)?;
    assembler::generate_rust_assembler(out_dir, "assembler.rs");
    let mut read = Vec::new();
    for compilation in meta::isle::get_isle_compilations(crate_dir, out_dir).items {
        let prefix = |dir: &Path, name: &str| Prefix {
            prefix: dir.display().to_string(),
            name: name.to_owned(),
        };
        let options = CodegenOptions {
            // The generated file is included in a module, where inner attributes are not allowed.
            // The names of the source files reach the comments of the generated code: they do not name this machine.
            prefixes: vec![
                prefix(out_dir, "<OUT_DIR>"),
                prefix(crate_dir, "<CRATE_DIR>"),
            ],
            split_match_arms: debug,
            match_arm_split_threshold: debug.then_some(DEBUG_MATCH_ARMS),
            ..CodegenOptions::default()
        };
        let code = isle::compile::from_files(compilation.paths()?, &options)?;
        std::fs::write(&compilation.output, code)?;
        read.extend(compilation.tracked_inputs);
    }
    Ok(read)
}
