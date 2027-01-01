//! The machine that a build is for: its architecture and the level of its instructions.

use rtc_codegen_common::backend::{CodegenError, CodegenOptions, Target};
use rtc_llvm_sys::{Llvm, Machine, MachineOptions};

/// The level of `build.cpu` that every machine of a target has.
const BASELINE: &str = "baseline";
/// The level that takes every feature of the machine that compiles.
const NATIVE: &str = "native";
/// The architecture that compiles.
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
/// The levels of x86-64 besides [`BASELINE`], which is the first one.
const LEVELS_X64: [&str; 3] = ["x86-64-v2", "x86-64-v3", "x86-64-v4"];

/// The features that `rustc` gives to the code of aarch64. A function goes into another one that has its features, so those
/// of the runtime need them in the program.
const FEATURES_ARM64: &str = "+v8a,+outline-atomics";

/// The processor of a build, as LLVM names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cpu {
    triple: &'static str,
    pub name: String,
    pub features: String,
}

impl Cpu {
    /// The processor of `options`. LLVM only warns of a name that it does not know, so it is checked here.
    pub fn of(llvm: Llvm, options: &CodegenOptions) -> Result<Self, CodegenError> {
        let wrong = |what: String| CodegenError::new("build.cpu", what);
        let (triple, baseline, features) = match options.target {
            Target::X64 => ("x86_64-unknown-linux-musl", LEVELS_X64[0], ""),
            Target::Arm64 => ("aarch64-unknown-linux-musl", "generic", FEATURES_ARM64),
        };
        let (name, features) = match &*options.cpu {
            BASELINE => (baseline.to_owned(), features.to_owned()),
            NATIVE if options.target == HOST => {
                let (name, own) = llvm.host();
                (name, [&*own, features].into_iter().filter(|some| !some.is_empty()).collect::<Vec<_>>().join(","))
            }
            NATIVE => return Err(wrong("`native` needs a machine of the target".to_owned())),
            level if options.target == Target::X64 && LEVELS_X64.contains(&level) => (level.to_owned(), String::new()),
            level => return Err(wrong(format!("`{level}` is not a level of the target"))),
        };
        Ok(Self { triple, name, features })
    }

    /// The name and the features of this machine when the build is for it. Without LLVM the build ends with its error.
    pub fn own(options: &CodegenOptions) -> String {
        let host = || Llvm::load().map(|llvm| format!("{:?}", llvm.host())).unwrap_or_default();
        if options.cpu == NATIVE { host() } else { String::new() }
    }

    /// The name and the features, as the attributes of a function have them.
    pub fn attributes(&self) -> (&str, &str) {
        (&self.name, &self.features)
    }

    /// A machine of this processor, for one thread.
    pub fn machine(&self, llvm: Llvm) -> Result<Machine, CodegenError> {
        let options = MachineOptions { triple: self.triple, cpu: &self.name, features: &self.features };
        Machine::new(llvm, options).map_err(|message| CodegenError::new("LLVM", message))
    }
}
