//! The `module::` codes of `contracts/resolution.md` (006 FR-005 to FR-009).

/// A module of the toolchain's `std/` that does not exist.
pub const UNKNOWN_STD: &str = "module::unknown-std";
/// An `rtx:` module without `[features] rtx = true`.
pub const RTX_DISABLED: &str = "module::rtx-disabled";
/// A package or crate that `rt.toml` does not declare.
pub const NOT_DECLARED: &str = "module::not-declared";
/// A file that does not exist.
pub const NOT_FOUND: &str = "module::not-found";
/// Two files that a specifier without extension names.
pub const AMBIGUOUS: &str = "module::ambiguous";
/// A file whose name matches only when case is ignored.
pub const CASE_MISMATCH: &str = "module::case-mismatch";
/// A file outside the root of the importing module.
pub const OUTSIDE_PROJECT: &str = "module::outside-project";
/// A path a package does not export.
pub const NO_EXPORT: &str = "module::no-export";
/// A scheme rt does not resolve.
pub const UNSUPPORTED_SCHEME: &str = "module::unsupported-scheme";
/// An extension rt does not import (006 FR-002).
pub const UNSUPPORTED_EXTENSION: &str = rtc_syntax::ext::UNSUPPORTED_EXTENSION;
/// An import of a server-only module into code that reaches the browser.
pub const SERVER_IN_CLIENT: &str = "module::server-in-client";
/// A certain read of a binding before the module that declares it has run.
pub const TDZ_CERTAIN: &str = "module::tdz-certain";
