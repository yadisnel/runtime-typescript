//! What an installed toolchain has (058 `contracts/api-distribution.md`): the program in `bin/`, the standard library in
//! `std/` and, for each target, the runtime in `lib/rt/<target>-<libc>/` and musl in `sysroot/musl-<target>/`.

use std::path::{Path, PathBuf};

use rt_names::{TARGETS, Target};
use rtc_link::inputs::{Libc, Toolchain};

/// The runtime every program is linked with.
const RUNTIME: &str = "librt_runtime.a";
/// The runtime that `rt build --release` optimizes with the program (052 FR-004).
pub(crate) const BITCODE: &str = "librt_runtime.bc";
/// What writes the counts of a program of `rt build --pgo-generate`.
const PROFILE: &str = "librt_profile.a";

/// The files of a target.
fn files(folder: &Path, target: Target) -> [PathBuf; 4] {
    let toolchain = Toolchain::new(folder);
    let library = |name: &str| toolchain.libraries(target, Libc::Musl).join(name);
    [library(RUNTIME), library(BITCODE), library(PROFILE), toolchain.musl(target)]
}

/// The first file that a target needs and the toolchain lacks.
#[must_use]
pub fn missing(folder: &Path, target: Target) -> Option<PathBuf> {
    files(folder, target).into_iter().find(|path| !path.exists())
}

/// The targets a toolchain builds for.
#[must_use]
pub fn installed(folder: &Path) -> Vec<Target> {
    TARGETS.iter().copied().filter(|target| missing(folder, *target).is_none()).collect()
}
