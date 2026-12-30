//! The compiled code of the packages of a project, which their registry has built (018 FR-007). It goes to the cache of the
//! user, where the build finds the objects of the modules that this program compiles to the same.

use std::path::Path;

use rt_blake3::hash;
use rt_pkg::archive::{CHECKSUM, hex};
use rt_pkg::registry::Registries;
use rt_pkg::trouble::Trouble;
use rt_pkg::verify::Compiled;
use rtc_cache::Store;
use rtc_codegen_common::backend::BuildMode;
use rtc_link::sbom::Package;

use crate::bill::Parts;
use crate::build::{Settings, package_cache};
use crate::record;

/// The folder, in the cache of a version of a package, with a file for each time that its registry was asked.
const ASKED: &str = "asked";

/// Asks each registry once for the code of each version of a package, and gives what the person should know of it. A
/// package without code is compiled here.
pub(crate) fn bring(parts: &Parts, cache: &Path, settings: &Settings) -> Vec<String> {
    // A release build compiles the whole program as one.
    if settings.is_offline || settings.code.mode == BuildMode::Release {
        return Vec::new();
    }
    let mut registries = Registries::new(cache.to_path_buf(), false);
    let mut warnings = Vec::new();
    for package in &parts.packages {
        let Some(address) = package.source.strip_prefix("registry+") else { continue };
        let store = Store::new(package_cache(cache, package));
        let (Some(source), false) = (&package.checksum, is_asked(&store, package, settings)) else { continue };
        let code = Compiled {
            name: &package.name,
            version: &package.version,
            source: &format!("{CHECKSUM}{source}"),
            target: settings.target.name,
            toolchain: env!("CARGO_PKG_VERSION"),
        };
        if let Err(why) = one(&mut registries, address, &code, &store) {
            warnings.push(format!("{why}; `{}` is compiled here", package.name));
        }
    }
    warnings
}

/// Whether this rt has asked for the code of a package before. The next time it has.
fn is_asked(store: &Store, package: &Package, settings: &Settings) -> bool {
    let asked = format!("{} {:?} {}", settings.target.name, package.checksum, record::version());
    let mark = store.root().join(ASKED).join(hex(&hash(asked.as_bytes())));
    // Without a cache that can be written there is nowhere to leave the code either.
    mark.exists() || std::fs::create_dir_all(store.root().join(ASKED)).and_then(|()| std::fs::write(&mark, "")).is_err()
}

fn one(registries: &mut Registries, address: &str, code: &Compiled<'_>, store: &Store) -> Result<(), String> {
    let Some(files) = registries.compiled(address, code).map_err(|trouble| told(&trouble))? else { return Ok(()) };
    let unwritten = |folder: &Path, error| format!("cannot write `{}`: {error}", folder.display());
    for (path, bytes) in &files {
        store.take(path, bytes).map_err(|error| unwritten(store.root(), error))?;
    }
    Ok(())
}

/// A trouble in one line.
fn told(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Missing(message) => message.clone(),
        Trouble::Wrong(report, _) => {
            let one = |found: &rtc_diag::Diagnostic| {
                [&found.message].into_iter().chain(&found.notes).cloned().collect::<Vec<_>>().join(": ")
            };
            report.diagnostics.iter().map(one).collect::<Vec<_>>().join("; ")
        }
    }
}
