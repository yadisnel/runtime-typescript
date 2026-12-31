//! The reference engine: a program that the official compiler emits to JavaScript, run by Node.js.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::runner::{Engine, Ran};
use crate::bounded::{self, Stop};
use crate::strict_suite::at;

/// The module that a folder of `std/` declares its functions of the runtime in.
const NATIVE: &str = "native.ts";

/// The hook that gives Node.js the resolution of rt: `rt:<name>` is `std/<name>/mod.js`, and a relative path may have no
/// extension or the one of TypeScript.
const RESOLVE_HOOK: &str = r#"import { registerHooks } from "node:module";
const library = new URL("./js/std/", import.meta.url);
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith("rt:")) {
      return next(new URL(`${specifier.slice(3)}/mod.js`, library).href, context);
    }
    if (/^\.{1,2}\//.test(specifier) && !/\.[cm]?js$/.test(specifier)) {
      const path = specifier.replace(/\.ts$/, "");
      try {
        return next(`${path}.js`, context);
      } catch {
        return next(`${path}/index.js`, context);
      }
    }
    return next(specifier, context);
  },
});
"#;

/// The options of the emission: no type is checked, since rt and `tsc-agree` do that.
const EMISSION: [&str; 9] = [
    "--noCheck",
    "--allowImportingTsExtensions",
    "--rewriteRelativeImportExtensions",
    "--target",
    "ES2024",
    "--module",
    "esnext",
    "--moduleResolution",
    "bundler",
];

/// The options of the check of a generated program, those of the projects that `rt new` makes.
const CHECK: [&str; 15] = [
    "--noEmit",
    "--strict",
    "--noUncheckedIndexedAccess",
    "--exactOptionalPropertyTypes",
    "--noImplicitOverride",
    "--moduleDetection",
    "force",
    "--target",
    "ESNext",
    "--lib",
    "ESNext,DOM",
    "--module",
    "esnext",
    "--moduleResolution",
    "bundler",
];
/// How many programs a run of the compiler checks.
const CHECKED_AT_ONCE: usize = 500;

/// The pinned TypeScript compiler and Node.js.
pub struct Node {
    /// The `tsc` executable.
    pub tsc: PathBuf,
    /// The `node` executable.
    pub node: PathBuf,
    /// The folder `std/`, with the modules written in TypeScript.
    pub library: PathBuf,
    /// The folder of the stand-ins: `<module>/native.ts` has the functions of the runtime of a module.
    pub shims: PathBuf,
    /// The declarations of the native types, for the check of the generated programs.
    pub environment: PathBuf,
}

impl Node {
    /// Puts in `to` the program `source` as `src/main.ts` with its modules, and the library when it has `rt:` imports.
    fn stage(&self, source: &Path, to: &Path) -> Result<Vec<PathBuf>, String> {
        let program = to.join("src");
        std::fs::create_dir_all(&program).map_err(at(&program))?;
        if source.file_name().is_some_and(|name| name == "main.ts") {
            copy(source.parent().unwrap_or(source), &program)?;
        } else {
            std::fs::copy(source, program.join("main.ts")).map_err(at(source))?;
        }
        let mut entries = vec![program.join("main.ts")];
        let mut uses_library = false;
        for path in sources(&program)? {
            uses_library |= std::fs::read_to_string(&path).map_err(at(&path))?.contains("\"rt:");
        }
        if uses_library {
            let library = to.join("std");
            copy(&self.library, &library)?;
            for path in sources(&library)?.iter().filter(|path| path.file_name().is_some_and(|name| name == NATIVE)) {
                self.stand_in(path, path.strip_prefix(&library).unwrap_or(path))?;
            }
            entries.extend(sources(&library)?);
        }
        Ok(entries)
    }

    /// Puts in `path`, the file `inner` of the library, the functions of its stand-in. One that has none throws.
    fn stand_in(&self, path: &Path, inner: &Path) -> Result<(), String> {
        let declared = std::fs::read_to_string(path).map_err(at(path))?;
        let shim = self.shims.join(inner);
        let mut text =
            if shim.is_file() { std::fs::read_to_string(&shim).map_err(at(&shim))? } else { declared.clone() };
        for name in declared.lines().filter_map(|line| line.strip_prefix("export declare function ")) {
            let name = name.split(['(', '<']).next().unwrap_or(name);
            let function = format!("export function {name}");
            if !text.contains(&format!("{function}(")) && !text.contains(&format!("{function}<")) {
                let _ = writeln!(text, "{function}(): never {{ throw new Error(\"{name} has no stand-in\"); }}");
            }
        }
        std::fs::write(path, text).map_err(at(path))
    }
}

impl Engine for Node {
    fn run(&self, source: &Path, work: &Path) -> Result<Ran, String> {
        let js = work.join("js");
        let hook = work.join("resolve.mjs");
        if !js.is_dir() {
            let staged = work.join("ts");
            let entries = self.stage(source, &staged)?;
            let emitted = Command::new(&self.tsc)
                .args(EMISSION)
                .arg("--outDir")
                .arg(&js)
                .arg("--rootDir")
                .arg(&staged)
                .args(entries)
                .output()
                .map_err(at(&self.tsc))?;
            if !js.join("src/main.js").is_file() {
                let errors = String::from_utf8_lossy(&emitted.stdout).into_owned();
                return Err(format!("{}: tsc: {errors}", source.display()));
            }
            let package = js.join("package.json");
            std::fs::write(&package, "{ \"type\": \"module\" }\n").map_err(at(&package))?;
            std::fs::write(&hook, RESOLVE_HOOK).map_err(at(&hook))?;
        }
        // The zone that rt has without `TZ` (JD-012).
        let mut command = Command::new(&self.node);
        command.env("TZ", "UTC").arg("--import").arg(format!("file://{}", hook.display())).arg(js.join("src/main.js"));
        match bounded::output(&mut command) {
            Ok(output) => Ok(output.into()),
            // What it wrote until then changes from run to run, so the reason takes its place.
            Err(stop @ Stop::Memory(_)) => Ok(Ran { stdout: stop.to_string(), errors: stop.to_string(), code: None }),
            Err(Stop::Io(error)) => Err(at(&self.node)(error)),
        }
    }

    fn check(&self, sources: &[PathBuf]) -> Result<String, String> {
        let mut errors = String::new();
        for some in sources.chunks(CHECKED_AT_ONCE) {
            let mut command = Command::new(&self.tsc);
            // Without color, the paths are those that were given.
            command.args(CHECK).args(["--pretty", "false"]).arg(&self.environment).args(some);
            let checked = command.output().map_err(at(&self.tsc))?;
            errors += &String::from_utf8_lossy(&checked.stdout);
        }
        Ok(errors)
    }
}

/// The `.ts` files under `folder`; none when it is absent.
fn sources(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop().filter(|folder| folder.is_dir()) {
        for entry in std::fs::read_dir(&folder).map_err(at(&folder))?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "ts") {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Copies the `.ts` files under `from` to `to`.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    for path in sources(from)? {
        let target = to.join(path.strip_prefix(from).unwrap_or(&path));
        let folder = target.parent().unwrap_or(to);
        std::fs::create_dir_all(folder).map_err(at(folder))?;
        std::fs::copy(&path, &target).map_err(at(&path))?;
    }
    Ok(())
}
