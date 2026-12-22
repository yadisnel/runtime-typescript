//! The catalogue of codes (016 FR-004, FR-005): a variant of [`Code`] per page of `catalogue/`, with what the page
//! says. The build script writes both the enum and the entries, in the order of their names.

use crate::diagnostic::{Diagnostic, Severity};

/// What the page of a code says.
#[derive(Clone, Copy, Debug)]
struct Entry {
    code: Code,
    name: &'static str,
    severity: Severity,
    summary: &'static str,
    help: &'static str,
    page: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/codes.rs"));

impl Code {
    /// Every code, in the order of their names.
    pub fn all() -> impl Iterator<Item = Self> {
        ENTRIES.iter().map(|entry| entry.code)
    }

    /// The code of a name (`strict::any`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        ENTRIES.binary_search_by(|entry| entry.name.cmp(name)).ok().map(|i| ENTRIES[i].code)
    }

    const fn entry(self) -> &'static Entry {
        &ENTRIES[self as usize]
    }

    /// The name, `family::name`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.entry().name
    }

    /// How serious its diagnostics are.
    #[must_use]
    pub const fn severity(self) -> Severity {
        self.entry().severity
    }

    /// What it means, in one sentence.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        self.entry().summary
    }

    /// What to do, in general; a diagnostic with something better to say has its own help.
    #[must_use]
    pub const fn help(self) -> &'static str {
        self.entry().help
    }

    /// The explanation, in Markdown.
    #[must_use]
    pub const fn page(self) -> &'static str {
        self.entry().page
    }

    /// A diagnostic of this code, with its severity and its help.
    #[must_use]
    pub fn diagnostic(self, message: impl Into<String>) -> Diagnostic {
        Diagnostic::error(self.name(), message).severity(self.severity()).help(self.help())
    }
}
