//! The suite of `suite.rs` with the back end of development builds.

#[path = "suite.rs"]
mod suite;

fn main() {
    suite::main(&rtc_codegen_cranelift::Cranelift, suite::Build::Development);
}
