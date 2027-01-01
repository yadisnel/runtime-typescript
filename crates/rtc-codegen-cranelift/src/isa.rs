//! The settings of the code generation for each target.

use rtc_codegen_common::backend::{CodegenError, CodegenOptions, Target};
use rtc_cranelift::isa::{Builder, OwnedTargetIsa, lookup_by_name};
use rtc_cranelift::settings::{self, Configurable, Flags};

/// The settings of every build, by name.
const SETTINGS: [(&str, &str); 8] = [
    ("opt_level", "speed"),
    ("preserve_frame_pointers", "true"),
    ("unwind_info", "true"),
    // A function with more than a page of locals touches each page of them, so an overflow cannot jump over the guard
    // page of the stack.
    ("enable_probestack", "true"),
    ("probestack_strategy", "inline"),
    // Every name is in the executable, at a known distance, so the code works at any address without the table of
    // addresses that `is_pic` goes through.
    ("is_pic", "false"),
    ("tls_model", "elf_gd"),
    // The verifier runs in the debug builds of the compiler.
    ("enable_verifier", if cfg!(debug_assertions) { "true" } else { "false" }),
];

/// The level of `build.cpu` that every machine of a target has.
const BASELINE: &str = "baseline";
/// The level that takes every feature of the machine that compiles.
const NATIVE: &str = "native";

/// The instruction set of `options`.
pub(crate) fn isa(options: &CodegenOptions) -> Result<OwnedTargetIsa, CodegenError> {
    let wrong = |what: String| CodegenError::new("build.cpu", what);
    let mut flags = settings::builder();
    for (name, value) in SETTINGS {
        flags.set(name, value).map_err(|error| CodegenError::new(name, error.to_string()))?;
    }
    let (triple, baseline) = match options.target {
        Target::X64 => ("x86_64-unknown-linux-musl", Some("x86-64-v2")),
        Target::Arm64 => ("aarch64-unknown-linux-musl", None),
    };
    let mut builder = lookup_by_name(triple).map_err(|error| wrong(error.to_string()))?;
    let enabled = match &*options.cpu {
        BASELINE => baseline.map_or(Ok(()), |level| builder.enable(level)),
        NATIVE if options.target == HOST => native(&mut builder),
        NATIVE => return Err(wrong("`native` needs a machine of the target".to_owned())),
        level => builder.enable(level),
    };
    enabled.map_err(|error| wrong(format!("`{}` is not a level of the target: {error}", options.cpu)))?;
    builder.finish(Flags::new(flags)).map_err(|error| wrong(error.to_string()))
}

/// The architecture that compiles.
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

/// The features of this machine when the build is for it.
pub(crate) fn processor(options: &CodegenOptions) -> String {
    if options.cpu == NATIVE { format!("{:?}", features()) } else { String::new() }
}

/// Enables the features of this machine that Cranelift uses.
fn native(builder: &mut Builder) -> settings::SetResult<()> {
    for (feature, present) in features() {
        if present {
            builder.enable(feature)?;
        }
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
fn features() -> [(&'static str, bool); 16] {
    use std::arch::is_x86_feature_detected as has;
    [
        ("has_sse3", has!("sse3")),
        ("has_ssse3", has!("ssse3")),
        ("has_cmpxchg16b", has!("cmpxchg16b")),
        ("has_sse41", has!("sse4.1")),
        ("has_sse42", has!("sse4.2")),
        ("has_popcnt", has!("popcnt")),
        ("has_avx", has!("avx")),
        ("has_avx2", has!("avx2")),
        ("has_fma", has!("fma")),
        ("has_bmi1", has!("bmi1")),
        ("has_bmi2", has!("bmi2")),
        ("has_lzcnt", has!("lzcnt")),
        ("has_avx512f", has!("avx512f")),
        ("has_avx512dq", has!("avx512dq")),
        ("has_avx512vl", has!("avx512vl")),
        ("has_avx512bitalg", has!("avx512bitalg")),
    ]
}

#[cfg(target_arch = "aarch64")]
fn features() -> [(&'static str, bool); 4] {
    use std::arch::is_aarch64_feature_detected as has;
    [("has_lse", has!("lse")), ("has_fp16", has!("fp16")), ("has_dotprod", has!("dotprod")), ("has_i8mm", has!("i8mm"))]
}
