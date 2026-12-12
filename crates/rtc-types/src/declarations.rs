//! Cached declarations (007 T021, FR-008): the declaration files of the standard library (`std/**/*.d.ts`) and of
//! crates (060) are parsed and checked once per toolchain version. The checker has no I/O: the cache is a value the
//! driver keeps (018) and gives back with the version and the declarations it was built from.

use crate::{Checked, Diagnostic, File, check_parsed, parse};

/// Declarations parsed and checked once, with the key they were built for.
#[derive(Clone, Debug)]
pub struct DeclarationCache {
    key: [u8; 32],
    modules: Vec<Option<rtc_swc::ast::Module>>,
    diagnostics: Vec<Diagnostic>,
}

impl DeclarationCache {
    /// Parses and checks `declarations` for the toolchain `version`.
    #[must_use]
    pub fn new(version: &str, declarations: &[File<'_>]) -> Self {
        let modules: Vec<Option<rtc_swc::ast::Module>> = declarations.iter().map(parse).collect();
        let diagnostics = check_parsed(declarations, modules.clone()).diagnostics;
        Self { key: key(version, declarations), modules, diagnostics }
    }

    /// Whether the cache was built for this version and these declarations.
    #[must_use]
    pub fn fits(&self, version: &str, declarations: &[File<'_>]) -> bool {
        self.key == key(version, declarations)
    }

    /// The errors of the declarations themselves, reported once, when the cache is built.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}

/// A program checked with cached declarations.
#[derive(Debug)]
pub struct WithCache {
    /// The program's errors; its files come after the declarations in the typed IR and in the diagnostics' file
    /// indices.
    pub checked: Checked,
    /// Whether the cache fitted, so the declarations were not parsed again.
    pub reused: bool,
}

/// Checks `files` with `declarations`, read from `cache` when it fits `version` and them; the declarations' own
/// errors are left to the cache.
#[must_use]
pub fn check_with(files: &[File<'_>], declarations: &[File<'_>], cache: &DeclarationCache, version: &str) -> WithCache {
    let reused = cache.fits(version, declarations);
    let mut modules = if reused { cache.modules.clone() } else { declarations.iter().map(parse).collect() };
    modules.extend(files.iter().map(parse));
    let all: Vec<File<'_>> = declarations.iter().chain(files).copied().collect();
    let mut checked = check_parsed(&all, modules);
    checked.diagnostics.retain(|d| d.file >= declarations.len());
    WithCache { checked, reused }
}

/// The key of a cache: a BLAKE3 hash of the version, then of each declaration's name and text.
fn key(version: &str, declarations: &[File<'_>]) -> [u8; 32] {
    let mut bytes = Vec::new();
    for part in std::iter::once(version).chain(declarations.iter().flat_map(|f| [f.name, f.text])) {
        bytes.extend_from_slice(&(part.len() as u64).to_le_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    rt_blake3::hash(&bytes)
}
