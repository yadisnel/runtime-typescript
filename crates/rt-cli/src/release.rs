//! What only a release build has (`contracts/api-llvm.md`): the options of LLVM, the profile of the program and the
//! runtime as bitcode.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{fs, io};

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
/// How a profile starts that LLVM reads: `\xfflprofi\x81`.
const PROFILE: [u8; 8] = *b"\xfflprofi\x81";
/// How the names start of the profiles in the cache.
const KEPT: &str = "pgo-";
/// How long a profile stays in the cache after it was written.
const OLD: Duration = Duration::from_hours(24);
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
        move |error: io::Error| format!("cannot read or write the profile `{name}`: {error}")
    };
    let content = fs::read(path).map_err(failed(path))?;
    let content = if content.starts_with(&RAW_PROFILE) { merged(path, cache)? } else { content };
    if !content.starts_with(&PROFILE) {
        return Err(format!("`{}` is not a profile", path.display()));
    }
    let place = kept(&content, cache).map_err(failed(cache))?;
    Ok(Profile::Use { path: place, content })
}

/// The profile with the counts of the run at `path`.
fn merged(path: &Path, cache: &Path) -> Result<Vec<u8>, String> {
    let tool = profdata().ok_or_else(|| format!("this toolchain has no `{PROFDATA}`, which reads a `.profraw`"))?;
    let made = own(cache);
    let failed = |error: io::Error| format!("cannot read the profile `{}`: {error}", path.display());
    fs::create_dir_all(cache).map_err(failed)?;
    let ran = Command::new(&tool).args(["merge", "-o"]).args([&made, path]).output().map_err(failed)?;
    if !ran.status.success() {
        return Err(format!("`{}` is not a whole profile: {}", path.display(), String::from_utf8_lossy(&ran.stderr)));
    }
    let content = fs::read(&made).map_err(failed)?;
    fs::remove_file(&made).map_err(failed)?;
    Ok(content)
}

/// A file that only this process writes.
fn own(cache: &Path) -> PathBuf {
    cache.join(format!("{KEPT}{}.new", std::process::id()))
}

/// Where the folder `cache` has the profile `content`, in a file of its own: LLVM reads it in the middle of a build, when
/// another build may have another profile or the program may have written the one of the person again. One that is there
/// stays as it is, as its time tells the next build that nothing has changed. Those that no build made for a day go.
fn kept(content: &[u8], cache: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(cache)?;
    let hash = u128::from_le_bytes(*rt_blake3::hash(content).first_chunk().unwrap_or(&[0; 16]));
    let place = cache.join(format!("{KEPT}{hash:032x}.profdata"));
    if fs::read(&place).is_ok_and(|before| before == content) {
        tidy(cache, &place)?;
        return Ok(place);
    }
    let made = own(cache);
    fs::write(&made, content)?;
    fs::rename(made, &place)?;
    tidy(cache, &place)?;
    Ok(place)
}

/// Takes out of `cache` the old profiles, except that of `place`.
fn tidy(cache: &Path, place: &Path) -> io::Result<()> {
    for entry in fs::read_dir(cache)? {
        let entry = entry?;
        let is_profile = entry.file_name().to_string_lossy().starts_with(KEPT);
        // Another build may take it out first.
        let changed = entry.metadata().and_then(|about| about.modified());
        let is_old = changed.is_ok_and(|time| time.elapsed().is_ok_and(|age| age > OLD));
        if is_profile && is_old && entry.path() != place {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::{Duration, Path, PathBuf, fs, kept};

    fn touch(path: &Path, time: SystemTime) {
        fs::File::options().write(true).open(path).and_then(|file| file.set_modified(time)).expect("its time");
    }

    #[test]
    fn each_profile_has_its_own_file_and_keeps_its_time() {
        let folder = std::env::temp_dir().join(format!("rt-kept-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let keep = |content: &[u8]| -> PathBuf { kept(content, &folder).expect("kept") };
        let (one, two) = (keep(b"one"), keep(b"two"));
        let read = |path: &Path| fs::read(path).expect("the profile");
        assert_eq!(
            (read(&one), read(&two)),
            (b"one".to_vec(), b"two".to_vec()),
            "a build does not take that of another"
        );
        let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        touch(&one, long_ago);
        touch(&two, long_ago);
        assert_eq!(keep(b"one"), one);
        assert_eq!(fs::metadata(&one).and_then(|about| about.modified()).expect("a time"), long_ago);
        // One that no build has made for a day goes, and nothing else of the folder does.
        assert!(!two.exists());
        fs::write(&one, "cut").expect("written");
        assert_eq!(read(&keep(b"one")), b"one");
        assert_eq!(fs::read_dir(&folder).expect("the folder").count(), 1);
        fs::remove_dir_all(&folder).expect("removed");
    }
}
