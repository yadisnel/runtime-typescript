//! The commands of the packages and of the workspaces, over projects on disk and registries of this machine (059, 061).

mod compiled;
mod deps;
mod module_new;
mod publish;
#[path = "../support/mod.rs"]
mod support;
#[path = "../toolchain/mod.rs"]
mod toolchain;
mod workspaces;
