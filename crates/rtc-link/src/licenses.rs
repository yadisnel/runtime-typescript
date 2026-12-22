//! The licenses that `<app> --rt-licenses` prints (D-015): the ones of what the program links from rt, from the Rust
//! toolchain and from musl.

use crate::inputs::Libc;
use crate::sbom::linked;

const RT: &str = include_str!("../../../LICENSE");
const RUST: &str = include_str!("../licenses/rust-std.txt");
const MUSL: &str = include_str!("../licenses/musl.txt");

/// The line between two texts.
const SEPARATOR: &str = "\n\n--------------------------------------------------------------------------------\n\n";

/// The licenses of a program that links the crates `rt-std-*` of `std_crates`, each under the name of what has it.
#[must_use]
pub fn text(std_crates: &[String], libc: Libc) -> String {
    let crates = linked(std_crates).into_iter();
    let notices = crates.flat_map(|found| found.notices.iter().map(|notice| (found.name, *notice)));
    let musl = (libc == Libc::Musl).then_some(("musl", MUSL));
    let texts = [(rt_names::PRODUCT, RT)].into_iter().chain(notices).chain([("rust-std", RUST)]).chain(musl);
    let parts: Vec<String> = texts.map(|(name, text)| format!("{name}\n\n{}", text.trim())).collect();
    parts.join(SEPARATOR) + "\n"
}
