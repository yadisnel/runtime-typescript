//! The back-end trait (`contracts/api-backend.md`).

use std::fmt;
use std::num::NonZeroUsize;

use rtc_ir::{Module, Program};

use crate::rt_lines::LineFragment;
use crate::type_tables::TypeFragment;

/// The architecture of the executable, always on Linux.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// `linux-x64`.
    X64,
    /// `linux-arm64`.
    Arm64,
}

impl Target {
    /// The name that `--target` takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::X64 => "linux-x64",
            Self::Arm64 => "linux-arm64",
        }
    }
}

/// What the build is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuildMode {
    /// `rt dev`, `rt run` and `rt check --run`.
    Development,
    /// `rt build --release`.
    Release,
    /// `rt test`.
    Test,
}

impl BuildMode {
    /// Its name in the keys of the cache.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Release => "release",
            Self::Test => "test",
        }
    }
}

/// The options of the code generation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CodegenOptions {
    /// The target.
    pub target: Target,
    /// The level of its instructions: `build.cpu`, `baseline` by default.
    pub cpu: String,
    /// What the build is for.
    pub mode: BuildMode,
    /// How many threads compile the modules of a program; the output does not depend on it.
    pub workers: NonZeroUsize,
}

impl CodegenOptions {
    /// The options of a build for the baseline of `target` with one thread.
    #[must_use]
    pub fn new(target: Target, mode: BuildMode) -> Self {
        Self { target, cpu: "baseline".to_owned(), mode, workers: NonZeroUsize::MIN }
    }
}

/// A relocatable object, with the parts of the tables that need the whole program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ObjectFile {
    /// The name of its module; `@program` for the program object.
    pub name: String,
    /// The ELF file.
    pub bytes: Vec<u8>,
    /// The places of the source of its functions.
    pub lines: LineFragment,
    /// Its types and its module bindings.
    pub types: TypeFragment,
}

/// Why a module has no code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodegenError {
    /// The module or the function.
    pub place: String,
    /// What is wrong with it.
    pub message: String,
}

impl CodegenError {
    /// An error in `place`.
    pub fn new(place: impl Into<String>, message: impl Into<String>) -> Self {
        Self { place: place.into(), message: message.into() }
    }
}

impl fmt::Display for CodegenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.message)
    }
}

impl std::error::Error for CodegenError {}

/// A back end.
pub trait Backend {
    /// Compiles one module to an ELF relocatable object.
    ///
    /// # Errors
    ///
    /// When the module has something the back end cannot compile.
    fn compile_module(&self, module: &Module, options: &CodegenOptions) -> Result<ObjectFile, CodegenError>;

    /// Compiles the program object (`contracts/program-object.md`) from the type fragments of the modules, with
    /// what initializes `program` and what answers its requests.
    ///
    /// # Errors
    ///
    /// Two modules that disagree about a type.
    fn compile_program_object(
        &self,
        types: &[&TypeFragment],
        program: &Program,
        options: &CodegenOptions,
    ) -> Result<ObjectFile, CodegenError>;

    /// Compiles every module, the program object and the object with the table of lines
    /// ([`rt_lines::object`](crate::rt_lines::object)).
    ///
    /// # Errors
    ///
    /// The first error of a module, or two modules that disagree about a type.
    fn compile_program(&self, program: &Program, options: &CodegenOptions) -> Result<Vec<ObjectFile>, CodegenError>;

    /// `"cranelift"` or `"llvm"`, recorded in the cache key.
    fn name(&self) -> &'static str;

    /// What this machine has, for a build whose code is for the machine that compiles, and nothing for any other: a cache
    /// that goes to another machine gives it no instruction that it does not have.
    fn processor(&self, _options: &CodegenOptions) -> String {
        String::new()
    }

    /// What the output depends on besides the program and the options, when the back end compiles the program as one: it
    /// goes into the key of the cache. `None` when each module has its object.
    fn whole(&self) -> Option<Vec<u8>> {
        None
    }
}
