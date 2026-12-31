//! The linker of rt.
//!
//! [`link()`] turns objects, archives and shared libraries into a position-independent executable for Linux, on x86-64 or
//! AArch64: a static one, or one that a dynamic loader starts when [`Options::interpreter`] is set. The phases follow
//! `wild`: the symbols are resolved, extracting the members of the archives that something needs ([`resolve`]); the
//! sections that nothing reaches are left out ([`gc`]); the relocations are scanned to know what goes in the GOT, the PLT
//! and the dynamic relocations ([`scan`]); every section gets its address ([`layout`]); and the bytes are written
//! ([`write`]).
//!
//! The unused sections are always left out, the table of unwind information is always written, the relocated data is
//! always read-only once the program starts, and the stack is never executable. The output depends only on the options and
//! on the inputs in their order.
//!
//! It reads and writes no file: the caller does.
#![forbid(unsafe_code)]

use std::fmt;

mod aarch64;
mod bits;
mod debug;
mod dynamic;
mod eh_frame;
mod file;
mod gc;
mod input;
mod layout;
mod machine;
mod merge;
pub mod parallel;
mod relocation;
mod resolve;
mod scan;
mod sections;
mod write;
mod x86_64;

/// A file of the link: an object, an archive or a shared library, which its contents tell.
#[derive(Clone, Copy, Debug)]
pub struct Input<'data> {
    /// The name that the errors say.
    pub name: &'data str,
    /// The contents.
    pub data: &'data [u8],
    /// The start of the names that the other files see of an archive. The other symbols that the archive defines are its
    /// own: two archives can define the same one, and neither takes that of the other.
    pub exports: Option<&'data str>,
}

/// How the executable is written.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options<'a> {
    /// The path of the dynamic loader. Without it the executable is static and shared libraries are not accepted.
    pub interpreter: Option<&'a str>,
    /// The build id of its note.
    pub build_id: &'a [u8],
    /// What happens with the symbols and the debugging information.
    pub debug: Debug<'a>,
    /// How many threads work. The bytes are the same with any number.
    pub threads: usize,
}

/// What happens with the symbols and the debugging information.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Debug<'a> {
    /// They stay in the executable.
    #[default]
    Keep,
    /// They are left out.
    Strip,
    /// They go to a second file with this name, which the executable names in `.gnu_debuglink`.
    Split(&'a str),
}

/// The result of a link.
#[derive(Clone, Debug)]
pub struct Output {
    /// The executable.
    pub executable: Vec<u8>,
    /// The file with the symbols and the debugging information, with [`Debug::Split`].
    pub debug: Option<Vec<u8>>,
    /// What takes the room of the executable.
    pub sizes: Sizes,
}

/// What takes the room of an executable, with its bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    /// Its sections.
    pub sections: Vec<(String, u64)>,
    /// The objects, with what is left of each one without the sections that nothing reaches. The strings that several
    /// objects share are of none.
    pub objects: Vec<(String, u64)>,
}

/// Why a link failed: one line for each problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// An error of a file.
    fn of(file: &str, message: impl fmt::Display) -> Self {
        Self(format!("{file}: {message}"))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

/// Bytes of a name for a message.
fn text(name: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(name)
}

/// Links the inputs into an executable that starts at `_start`.
///
/// # Errors
///
/// A damaged or unsupported input, a symbol that nothing defines or that two inputs define, and a relocation that cannot
/// be written, each with the file where it is.
pub fn link(options: &Options<'_>, inputs: &[Input<'_>]) -> Result<Output> {
    let mut program = resolve::resolve(options, inputs)?;
    let frames = eh_frame::parse(&program)?;
    gc::mark(&mut program, &frames)?;
    let needs = scan::scan(&program, options.threads)?;
    let layout = layout::layout(options, &program, &frames, &needs)?;
    write::write(options, &program, &layout)
}
