//! What only a release build has (052 `contracts/api-llvm.md`): the options of LLVM, the profile of the program and the
//! runtime as bitcode.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rt_project::project::toolchain;
use rtc_codegen_common::backend::{Backend, BuildMode};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_llvm::{LlvmBackend, Lto, Profile, Runtime};
use rtc_diag::Code;
use rtc_link::inputs::{Program, Toolchain, inputs};
use rtc_link::needs::needed;

use crate::args::Invocation;
use crate::build::{Failure, Settings};
use crate::commands::{Output, exit};
use crate::toolchain::BITCODE;

/// The program of LLVM that puts the profiles of several runs in one file.
const PROFDATA: &str = "llvm-profdata";
/// How a file with the counts of one run starts, read as a number of 64 bits: `\xffrofl\r\x81`, with the letters `lpr`.
const RAW_PROFILE: [u8; 8] = 0xFF6C_7072_6F66_7281_u64.to_le_bytes();
/// The options that only a release build has.
const OPTIONS: [&str; 3] = ["--lto", "--pgo", "--pgo-generate"];

/// The back end of `rt build`, with what the command line says of LLVM.
///
/// # Errors
///
/// What the command prints for an option that does not go with the others, or a profile that cannot be read.
pub fn asked(invocation: &Invocation, settings: Settings) -> Result<Settings, Output> {
    let is_release = settings.code.mode == BuildMode::Release;
    let given = |option: &&str| invocation.has(option) || invocation.value(option).is_some();
    if let Some(option) = OPTIONS.iter().find(|option| !is_release && given(option)) {
        return Err(Output::error(&format!("`{option}` goes with `--release`"), exit::USAGE));
    }
    let lto = invocation.value("--lto").and_then(Lto::from_name).unwrap_or_default();
    let profile = match (invocation.has("--pgo-generate"), invocation.value("--pgo")) {
        (true, Some(_)) => {
            return Err(Output::error("`--pgo` and `--pgo-generate` are two builds", exit::USAGE));
        }
        (true, None) => Profile::Generate,
        (false, Some(path)) => {
            let path = invocation.folder().join(path);
            profile(&path, &settings.cache).map_err(|error| Output::error(&error, exit::USAGE))?
        }
        (false, None) => Profile::None,
    };
    Ok(Settings { llvm: LlvmBackend { lto, profile, ..settings.llvm }, ..settings })
}

/// The profile at `path`. One that a program wrote is put in the form that LLVM reads, in the folder `cache`.
fn profile(path: &Path, cache: &Path) -> Result<Profile, String> {
    let failed = |path: &Path| {
        let name = path.display().to_string();
        move |error: std::io::Error| format!("cannot read or write the profile `{name}`: {error}")
    };
    let content = fs::read(path).map_err(failed(path))?;
    if !content.starts_with(&RAW_PROFILE) {
        return Ok(Profile::Use { path: path.to_path_buf(), content });
    }
    fs::create_dir_all(cache).map_err(failed(cache))?;
    let indexed = cache.join("pgo.profdata");
    let tool = profdata().ok_or_else(|| format!("this toolchain has no `{PROFDATA}`, which reads a `.profraw`"))?;
    let ran = Command::new(&tool).args(["merge", "-o"]).args([&indexed, path]).output().map_err(failed(&tool))?;
    if !ran.status.success() {
        return Err(format!("`{}` is not a whole profile: {}", path.display(), String::from_utf8_lossy(&ran.stderr)));
    }
    let content = fs::read(&indexed).map_err(failed(&indexed))?;
    Ok(Profile::Use { path: indexed, content })
}

/// `llvm-profdata`: that of the toolchain or, in an `rt` built for development, that of `rustc`.
fn profdata() -> Option<PathBuf> {
    let own = toolchain().join("bin").join(PROFDATA);
    if own.is_file() { Some(own) } else { rtc_codegen_llvm::tool(PROFDATA) }
}

/// Where the toolchain has the runtime as bitcode.
#[must_use]
pub fn bitcode(settings: &Settings) -> PathBuf {
    Toolchain::new(toolchain()).libraries(settings.target, settings.libc).join(BITCODE)
}

/// The back end of a build, for the whole program.
///
/// # Errors
///
/// A file of the toolchain that is missing.
pub fn backend(settings: &Settings) -> Result<Box<dyn Backend + Sync>, Failure> {
    if settings.code.mode != BuildMode::Release {
        return Ok(Box::new(Cranelift));
    }
    if settings.llvm.lto == Lto::Thin {
        return Ok(Box::new(settings.llvm.clone()));
    }
    let path = bitcode(settings);
    let bitcode = fs::read(&path).map_err(|_| {
        let message = format!("a file to build for `{}` is missing: `{}`", settings.target.name, path.display());
        Failure::Found(vec![Code::BuildTargetMissing.diagnostic(message)])
    })?;
    let program = Program { profile: settings.llvm.profile.is_generated(), ..settings.native.program() };
    let others = inputs(&Toolchain::new(toolchain()), settings.target, settings.libc, &program, Path::new("/"))
        .map_err(Failure::Found)?;
    let runtime = Runtime { bitcode, needed: needed(&others).map_err(Failure::Other)? };
    Ok(Box::new(LlvmBackend { runtime: Some(runtime), ..settings.llvm.clone() }))
}
