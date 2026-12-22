//! What a diagnostic holds (016 FR-001).

/// How serious a diagnostic is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// It stops the build.
    Error,
    /// It stops the build only when warnings are denied.
    Warning,
    /// It informs.
    Note,
}

impl Severity {
    /// The word the outputs use; SARIF has the same three levels.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
        }
    }
}

/// A piece of a source file, in byte offsets counted after a byte order mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    /// The index of the file in the list of sources.
    pub file: usize,
    /// The first byte.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

/// A span with what it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    /// The piece of source.
    pub span: Span,
    /// The text beside the underline; empty for none.
    pub text: String,
}

/// One change of a rewrite: the bytes of a span replaced by a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// What is replaced; an empty span inserts.
    pub span: Span,
    /// The new text.
    pub text: String,
}

/// A message of the compiler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// The code, `family::name`.
    pub code: &'static str,
    /// How serious it is.
    pub severity: Severity,
    /// What is wrong, in one line.
    pub message: String,
    /// Where, with the text under it; none for a diagnostic of the project as a whole.
    pub primary: Option<Label>,
    /// Other places that explain it.
    pub secondary: Vec<Label>,
    /// What to do.
    pub help: Option<String>,
    /// The rewrite, when a machine can apply it.
    pub edits: Vec<Edit>,
    /// Further facts.
    pub notes: Vec<String>,
}

impl Diagnostic {
    /// An error with a code and a message, and nothing else yet.
    #[must_use]
    pub fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message: message.into(),
            primary: None,
            secondary: Vec::new(),
            help: None,
            edits: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// The same diagnostic with another severity.
    #[must_use]
    pub fn severity(self, severity: Severity) -> Self {
        Self { severity, ..self }
    }

    /// The same diagnostic at a span, with the text under it.
    #[must_use]
    pub fn at(self, span: Span, text: impl Into<String>) -> Self {
        Self { primary: Some(Label { span, text: text.into() }), ..self }
    }

    /// The same diagnostic with one more place that explains it.
    #[must_use]
    pub fn label(mut self, span: Span, text: impl Into<String>) -> Self {
        self.secondary.push(Label { span, text: text.into() });
        self
    }

    /// The same diagnostic with what to do.
    #[must_use]
    pub fn help(self, help: impl Into<String>) -> Self {
        Self { help: Some(help.into()), ..self }
    }

    /// The same diagnostic with one more change in its rewrite.
    #[must_use]
    pub fn edit(mut self, span: Span, text: impl Into<String>) -> Self {
        self.edits.push(Edit { span, text: text.into() });
        self
    }

    /// The same diagnostic with one more fact.
    #[must_use]
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

/// Where a source file comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// The project.
    #[default]
    Project,
    /// A module of the standard library, by its name (`rt:collections`).
    Standard(String),
    /// A dependency, by its name.
    Dependency(String),
}

/// A source file the diagnostics point into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The path, relative to the project's root for a file of the project.
    pub path: String,
    /// The text.
    pub text: String,
    /// Where it comes from.
    pub origin: Origin,
}

impl Source {
    /// A file of the project.
    #[must_use]
    pub fn project(path: impl Into<String>, text: impl Into<String>) -> Self {
        Self { path: path.into(), text: text.into(), origin: Origin::Project }
    }
}
