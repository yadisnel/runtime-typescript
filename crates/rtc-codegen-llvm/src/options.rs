//! What a release build asks of the back end (052 `contracts/api-llvm.md`).

use std::collections::HashSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rtc_ir::Program;

use rtc_codegen_common::names::symbol;

use crate::program::ROOTS;

/// How the modules are optimized together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lto {
    /// The whole program as one, with the runtime.
    #[default]
    Full,
    /// Each module with the small functions of the others. The runtime stays as the toolchain compiled it.
    Thin,
}

impl Lto {
    /// The one that `--lto` calls `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "full" => Some(Self::Full),
            "thin" => Some(Self::Thin),
            _ => None,
        }
    }
}

/// What a build does with the profile of the program.
#[derive(Clone, Default)]
pub enum Profile {
    /// Nothing.
    #[default]
    None,
    /// The executable counts how many times its code runs and writes it when it ends.
    Generate,
    /// The code is laid out for the runs that a profile counted.
    Use {
        /// Its file, in the indexed form of `llvm-profdata`.
        path: PathBuf,
        /// What the file has, which goes into the key of the cache.
        content: Vec<u8>,
    },
}

impl Profile {
    /// Whether the program writes one.
    #[must_use]
    pub fn is_generated(&self) -> bool {
        matches!(self, Self::Generate)
    }
}

impl fmt::Debug for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Generate => f.write_str("Generate"),
            Self::Use { path, .. } => f.debug_struct("Use").field("path", path).finish_non_exhaustive(),
        }
    }
}

/// How much of a program its profile has.
#[derive(Debug, Default)]
pub struct Matches {
    found: AtomicUsize,
    all: AtomicUsize,
}

impl Matches {
    pub(crate) fn add(&self, (found, all): (usize, usize)) {
        self.found.fetch_add(found, Ordering::Relaxed);
        self.all.fetch_add(all, Ordering::Relaxed);
    }

    /// The functions with the counts of the profile and all those of the program: zeros when nothing was compiled with one.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (self.found.load(Ordering::Relaxed), self.all.load(Ordering::Relaxed))
    }
}

/// The runtime as bitcode, which goes into the program (FR-004).
#[derive(Clone, Default)]
pub struct Runtime {
    /// Its module.
    pub bitcode: Vec<u8>,
    /// The names that the rest of the link looks for in it: `main`, and those that a native crate calls.
    pub needed: Vec<String>,
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime").field("needed", &self.needed).finish_non_exhaustive()
    }
}

/// The back end.
#[derive(Clone, Debug, Default)]
pub struct LlvmBackend {
    /// How the modules are optimized together.
    pub lto: Lto,
    /// What it does with the profile of the program.
    pub profile: Profile,
    /// The runtime, when it goes into the program.
    pub runtime: Option<Runtime>,
    /// Whether the objects run in the memory of a process that is there already, as those of the tests of 012 do, and not
    /// in an executable: the bindings are then wherever the process puts them.
    pub is_loaded: bool,
    /// What the builds of this back end found in the profile. The copies of the back end share it.
    pub matches: Arc<Matches>,
}

impl LlvmBackend {
    /// The names that the rest of the executable looks for. A process that loads the objects calls the functions without a
    /// path in their name.
    pub(crate) fn roots(&self, program: &Program) -> HashSet<String> {
        let functions = program.modules.iter().flat_map(|module| &module.functions);
        let called = functions.filter(|function| self.is_loaded && !function.name.contains('#'));
        let needed = self.runtime.iter().flat_map(|runtime| &runtime.needed);
        let named = ROOTS.into_iter().map(str::to_owned).chain(needed.cloned());
        named.chain(called.map(|function| symbol(&function.name))).collect()
    }

    /// The passes that put the counts of the runs in a module, or the code that counts them.
    pub(crate) fn profile_passes(&self) -> Option<&'static str> {
        match self.profile {
            Profile::None => None,
            Profile::Generate => Some("pgo-instr-gen,instrprof"),
            Profile::Use { .. } => Some("pgo-instr-use"),
        }
    }

    /// The passes that a module goes through before it meets the others.
    pub(crate) fn first_passes(&self) -> String {
        let kind = if self.lto == Lto::Thin { "thinlto" } else { "lto" };
        format!("{kind}-pre-link<O3>")
    }

    /// What the key of the cache has of it.
    pub(crate) fn key(&self) -> Vec<u8> {
        // The path of a profile says nothing of the output.
        let profile: &[u8] = match &self.profile {
            Profile::None => b"none",
            Profile::Generate => b"generate",
            Profile::Use { content, .. } => content,
        };
        let runtime = self.runtime.as_ref().map(|runtime| &*runtime.bitcode).unwrap_or_default();
        let needed = self.runtime.as_ref().map(|runtime| &runtime.needed);
        let mut out = format!("{:?} {} {needed:?} {} ", self.lto, self.is_loaded, profile.len()).into_bytes();
        out.extend_from_slice(profile);
        out.extend_from_slice(runtime);
        out
    }
}
