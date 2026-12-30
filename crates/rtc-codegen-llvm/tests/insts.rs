//! The suite of `rtc-codegen-cranelift/tests/insts/suite.rs` with the back end of release builds (052 SC-001).

#[path = "../../rtc-codegen-cranelift/tests/insts/suite.rs"]
mod suite;

fn main() {
    suite::main(&rtc_codegen_llvm::LlvmBackend { is_loaded: true, ..Default::default() }, suite::Build::Release);
}
