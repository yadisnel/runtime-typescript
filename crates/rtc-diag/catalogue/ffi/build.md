+++
severity = "error"
summary = "A Rust crate of the project does not compile."
help = "Fix the crate; `cargo check` in its folder shows the same error."
+++

rt compiles the crates of `[crates]`, and those of the dependencies with `crate`, with the Rust of the machine. The
message is the one of the Rust compiler, at its place. Without a place, it is from cargo: a crate that is not in the
registry, a version that does not exist, or a target that is not installed. `rt doctor` tells whether Rust and its
targets are there.
