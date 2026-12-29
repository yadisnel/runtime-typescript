//! Why the dependencies of a project cannot be read, resolved or fetched.

use rtc_diag::{Code, Diagnostic, Report, Source};

/// Why there is no project to work on.
#[derive(Debug)]
pub enum Trouble {
    /// A file is missing or cannot be read.
    Missing(String),
    /// Something of the project is wrong.
    Wrong(Report, Vec<Source>),
}

impl Trouble {
    /// A problem of a dependency, at no place of a file.
    #[must_use]
    pub fn of(code: Code, message: impl Into<String>) -> Self {
        Self::from(code.diagnostic(message))
    }

    /// Whether every problem has this code.
    #[must_use]
    pub fn is(&self, code: Code) -> bool {
        matches!(self, Self::Wrong(report, _) if report.diagnostics.iter().all(|d| d.code == code.name()))
    }

    /// The messages, for whoever has no terminal.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Missing(message) => message.clone(),
            Self::Wrong(report, _) => {
                report.diagnostics.iter().map(|d| d.message.clone()).collect::<Vec<_>>().join("\n")
            }
        }
    }
}

impl From<Diagnostic> for Trouble {
    fn from(one: Diagnostic) -> Self {
        Self::Wrong(Report::new(vec![one]), Vec::new())
    }
}
