//! crates: rt-abi, rt-tz, rtc-analysis, rtc-codegen-common, rtc-codegen-cranelift, rtc-codegen-harness, rtc-ir, rtc-lower, rtc-resolve, rtc-types
//! The decoders of `rt:json` (026 FR-002, FR-003, T008): `fuzz/programs/json_typed.ts`, compiled once in the process,
//! reads any text as a type, and gives the value or the issues that `JSON.parse` and the validator of the type give.

#[path = "../programs/compiled.rs"]
mod compiled;

use compiled::compiled;
use rtc_codegen_harness::Program;

const PROGRAM: &str = include_str!("../programs/json_typed.ts");

thread_local! {
    /// The process has one program, on the thread that fuzzes.
    static COMPILED: Program = compiled(PROGRAM);
}

/// Compiles the program, which is no time of an input.
pub fn prepare() {
    COMPILED.with(|_| ());
}

/// Checks the input as a text.
pub fn fuzz(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else { return };
    COMPILED.with(|program| assert_eq!(program.call_with("fuzz", [text, ""]), "", "{text:?}"));
}
