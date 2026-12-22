//! What an installed toolchain has (058 `contracts/api-distribution.md`): the program in `bin/`, the standard library in
//! `std/` and, for each target, the runtime in `lib/rt/<target>/` and musl in `sysroot/musl-<target>/`.

use std::path::{Path, PathBuf};

use rt_names::{TARGETS, Target};

/// The runtime every program is linked with.
const RUNTIME: &str = "librt_runtime.a";

/// The files of a target.
fn files(folder: &Path, target: Target) -> [PathBuf; 2] {
    let runtime = folder.join("lib/rt").join(target.name).join(RUNTIME);
    [runtime, folder.join("sysroot").join(format!("musl-{}", target.name))]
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
