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
const ASSETS: [&str; 13] =
    [".png", ".jpg", ".jpeg", ".webp", ".avif", ".gif", ".svg", ".css", ".woff2", ".ttf", ".otf", ".txt", ".md"];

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
