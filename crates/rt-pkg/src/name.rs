//! The names of the packages: `dates`, or `@acme/dates` with a scope.

/// What the name of a package is made of.
pub const NAME_RULE: &str = "a name has lowercase letters, digits and hyphens, and starts with a letter";

/// The scope of a package without one, in the addresses of a registry.
pub const NO_SCOPE: &str = "_";

/// Whether a text can be the name of a package without a scope, or a scope.
#[must_use]
pub fn is_word(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether a text can be the name of a package, with its scope or without one.
#[must_use]
pub fn is_name(text: &str) -> bool {
    match text.strip_prefix('@') {
        Some(rest) => rest.split_once('/').is_some_and(|(scope, name)| is_word(scope) && is_word(name)),
        None => is_word(text),
    }
}

/// What the name of a crate of Rust is made of.
pub const CRATE_NAME_RULE: &str =
    "a crate has lowercase letters, digits, hyphens and low lines in its name, and starts with a letter";

/// Whether a text can be the name of a crate of Rust.
#[must_use]
pub fn is_crate_name(text: &str) -> bool {
    is_word(&text.replace('_', "-"))
}

/// The scope and the name of a package, as a registry writes them.
#[must_use]
pub fn parts(name: &str) -> (&str, &str) {
    name.strip_prefix('@').and_then(|rest| rest.split_once('/')).unwrap_or((NO_SCOPE, name))
}
