//! Every name that a person sees in rt, kept in one place (D-001). Renaming the product, a file or a prefix is a change
//! of this crate and of its tests, which compare each constant with the decision log.

#![forbid(unsafe_code)]

/// Product name.
pub const PRODUCT: &str = "rt";
/// Name of the command-line tool.
pub const CLI: &str = "rt";
/// Prefix of standard library modules: `rt:http`.
pub const STD_MODULE_PREFIX: &str = "rt:";
/// Prefix of experimental modules: `rtx:ai`.
pub const EXPERIMENTAL_MODULE_PREFIX: &str = "rtx:";
/// Prefix of imports of Rust crates through FFI: `crate:image`.
pub const CRATE_MODULE_PREFIX: &str = "crate:";
/// Prefix of the symbols that join native code to a program (060): the functions of a crate, and those of the runtime
/// that they call.
pub const NATIVE_PREFIX: &str = "rt_ffi_";
/// Manifest file of a project.
pub const MANIFEST_FILE: &str = "rt.toml";
/// Lock file of a project.
pub const LOCK_FILE: &str = "rt.lock";
/// Address of the default package registry (D-014).
pub const DEFAULT_REGISTRY: &str = "https://registry.rt.invalid";
/// Address of the releases of rt (D-030).
pub const RELEASES: &str = "https://github.com/yadisnel/runtime-typescript/releases";
/// URL prefix reserved for the runtime's own endpoints.
pub const RESERVED_URL_PREFIX: &str = "/_rt/";
/// URL prefix of hashed assets.
pub const ASSET_URL_PREFIX: &str = "/_a/";
/// Prefix of the environment variables that rt reads.
pub const ENV_PREFIX: &str = "RT_";

/// A build target of rt (D-002): Linux on one architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// Name used by `--target`.
    pub name: &'static str,
    /// Rust triple of the static musl build.
    pub musl_triple: &'static str,
    /// Rust triple of the glibc build.
    pub gnu_triple: &'static str,
}

impl Target {
    /// Finds a target by its `--target` name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        TARGETS.iter().copied().find(|target| target.name == name)
    }
}

/// Linux on `x86_64`.
pub const LINUX_X64: Target =
    Target { name: "linux-x64", musl_triple: "x86_64-unknown-linux-musl", gnu_triple: "x86_64-unknown-linux-gnu" };
/// Linux on arm64.
pub const LINUX_ARM64: Target =
    Target { name: "linux-arm64", musl_triple: "aarch64-unknown-linux-musl", gnu_triple: "aarch64-unknown-linux-gnu" };
/// Every target, in the order the CLI lists them.
pub const TARGETS: &[Target] = &[LINUX_X64, LINUX_ARM64];

/// Full name of an rt environment variable: `env_var("LOG")` is `RT_LOG`.
#[must_use]
pub fn env_var(name: &str) -> String {
    format!("{ENV_PREFIX}{name}")
}
