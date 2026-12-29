//! The kinds of module a file's extension names (006 FR-001, FR-002 and FR-009).

use crate::parse::FileKind;

/// What a module is, by its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleKind {
    /// TypeScript source, parsed as the kind says.
    Source(FileKind),
    /// A JSON file, a module only when imported `with { type: "json" }`.
    Json,
    /// An asset of 045.
    Asset,
    /// JavaScript or an extension rt does not import: `module::unsupported-extension`.
    Unsupported,
}

/// The extensions of declaration files, tried before the source ones.
const DECLARATION: [&str; 2] = [".d.ts", ".d.mts"];
/// The extensions of TypeScript source without JSX.
const SOURCE: [&str; 2] = [".ts", ".mts"];
/// The extension of TypeScript source with JSX.
const TSX: [&str; 1] = [".tsx"];
/// The extension of JSON modules.
const JSON: [&str; 1] = [".json"];
/// The extensions of asset modules (FR-009); `.module.css` ends in `.css`.
const ASSETS: [&str; 14] = [
    ".png", ".jpg", ".jpeg", ".webp", ".avif", ".gif", ".svg", ".css", ".woff2", ".woff", ".ttf", ".otf", ".txt", ".md",
];

/// The kind of module of a path, by its extension, whatever its case.
#[must_use]
pub fn classify(path: &str) -> ModuleKind {
    let path = path.to_ascii_lowercase();
    let ends = |list: &[&str]| list.iter().any(|ext| path.ends_with(ext));
    if ends(&DECLARATION) {
        ModuleKind::Source(FileKind::Dts)
    } else if ends(&SOURCE) {
        ModuleKind::Source(FileKind::Ts)
    } else if ends(&TSX) {
        ModuleKind::Source(FileKind::Tsx)
    } else if ends(&JSON) {
        ModuleKind::Json
    } else if ends(&ASSETS) {
        ModuleKind::Asset
    } else {
        ModuleKind::Unsupported
    }
}

/// The code of an import rt does not take (006 FR-002).
pub const UNSUPPORTED_EXTENSION: &str = "module::unsupported-extension";

/// Why an import is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportError {
    /// [`UNSUPPORTED_EXTENSION`].
    pub code: &'static str,
    /// What is wrong, for the diagnostic.
    pub message: String,
}

/// The kind of module an import of `path` brings, `json` saying whether it carries `with { type: "json" }`.
///
/// # Errors
///
/// JavaScript, an extension rt does not import, a `.json` file without the attribute, or the attribute on another
/// file: `module::unsupported-extension`.
pub fn check_import(path: &str, json: bool) -> Result<ModuleKind, ImportError> {
    let kind = classify(path);
    let refused = |message: String| Err(ImportError { code: UNSUPPORTED_EXTENSION, message });
    match (kind, json) {
        (ModuleKind::Json, true) => Ok(kind),
        (ModuleKind::Json, false) => refused(format!("`{path}` is JSON: import it with {{ type: \"json\" }}")),
        (_, true) => refused(format!("only a .json file is imported with {{ type: \"json\" }}, not `{path}`")),
        (ModuleKind::Unsupported, false) if is_javascript(path) => {
            refused(format!("`{path}` is JavaScript: rt imports TypeScript"))
        }
        (ModuleKind::Unsupported, false) => {
            refused(format!("`{path}` cannot be imported: its extension is not one rt takes"))
        }
        (_, false) => Ok(kind),
    }
}

/// The extensions of JavaScript files.
const JAVASCRIPT: [&str; 4] = [".js", ".jsx", ".cjs", ".mjs"];

/// Whether a path is a JavaScript file, by its extension.
#[must_use]
pub fn is_javascript(path: &str) -> bool {
    ends_with_any(path, &JAVASCRIPT)
}

/// Whether a path ends with one of the extensions, whatever its case.
fn ends_with_any(path: &str, list: &[&str]) -> bool {
    let path = path.to_ascii_lowercase();
    list.iter().any(|ext| path.ends_with(ext))
}
