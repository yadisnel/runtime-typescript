//! The rules, one function each.

mod a11y;
mod catches;
mod comments;
mod console;
pub mod exports;
mod library;
mod native;
mod null;
mod numbers;
mod promises;
mod prose;
mod secrets;
mod shadowing;
mod sql;
mod tests;
mod unreachable;
mod unused;

use rtc_diag::Diagnostic;

use crate::module::Module;

/// A rule about one module: it adds what it finds.
pub type Rule = fn(&Module<'_>, &mut Vec<Diagnostic>);

/// The rules that look at a module by itself.
pub const OF_A_MODULE: [Rule; 23] = [
    a11y::check,
    unused::variables,
    unused::imports,
    unreachable::check,
    promises::floating,
    promises::in_loops,
    shadowing::check,
    console::check,
    library::unsafe_html,
    library::csrf_off,
    library::static_nonce,
    library::metric_cardinality,
    native::check,
    secrets::check,
    sql::check,
    null::check,
    numbers::positions,
    numbers::money,
    catches::check,
    comments::unfinished,
    comments::silencers,
    tests::check,
    prose::check,
];
