+++
severity = "error"
summary = "A crate was made for another version of rt."
help = "Ask for the version of the crate `rt` that comes with the toolchain, and run the command again."
+++

The crate `rt`, with `#[rt::export]`, comes with the toolchain and has its version. What it writes for a program changes
with it, so a crate that asks for another version cannot be linked. The dependency `rt` in the `Cargo.toml` of the crate
is the one to change; for a crate of the registry, take a version of it that was published for this rt.
