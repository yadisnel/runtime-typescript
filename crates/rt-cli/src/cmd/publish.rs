//! `rt publish` and `rt yank` (061 `contracts/api-registry.md`).

use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_names::MANIFEST_FILE;
use rt_pkg::name::{is_name, parts};
use rt_pkg::prepare::{Options, Session};
use rt_pkg::publish::{Packed, Unfit};
use rt_pkg::store::user_cache;
use rt_pkg::version::Version;
use rt_project::project::Project;

use crate::args::Invocation;
use crate::cmd::check::whole;
use crate::cmd::login::{Stopped, account, registry, shown};
use crate::cmd::members::{Member, members};
use crate::commands::Output;

/// Where `--dry-run` leaves the archive, from the root of the project.
const ARCHIVES: &str = ".rt/publish";

/// `rt publish`.
pub fn publish(invocation: &Invocation) -> Output {
    shown(invocation, published(invocation))
}

fn published(invocation: &Invocation) -> Result<Output, Stopped> {
    let members = members(invocation)?;
    let [member] = members.as_slice() else {
        return Err(Stopped::Usage("`rt publish` publishes one package: choose it with `-p`".to_owned()));
    };
    let place = member.project.place()?;
    let packed = Packed::of(&place, &member.project.local()).map_err(|unfit| match unfit {
        Unfit::Disk(why) => Stopped::Machine(why),
        Unfit::Package(why) => Stopped::Refused(why),
    })?;
    let registry = registry(invocation)?;
    // Before the long part, so that who has no account knows it at once.
    let account = if invocation.has("--dry-run") { None } else { Some(account(&registry)?) };
    let checked = checked(invocation, &packed)?;
    if checked.code != 0 {
        return Ok(checked);
    }
    let Some(mut account) = account else { return kept(&place.root, &packed) };
    account.publish(&packed)?;
    let Packed { name, version, .. } = &packed;
    Ok(Output::note(format!("published `{name}` {version} in `{registry}`, which builds it now for each target\n")))
}

/// A folder of the cache that goes away with this value.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        // What stays is in the cache.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(folder: &Path, packed: &Packed) -> io::Result<()> {
    for (path, bytes) in &packed.files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        fs::write(path, bytes)?;
    }
    Ok(())
}

/// Checks the package as whoever installs it has it: only its files, with its dependencies from the registry.
fn checked(invocation: &Invocation, packed: &Packed) -> Result<Output, Stopped> {
    let none = || Stopped::Machine("neither `XDG_CACHE_HOME` nor `HOME` is set".to_owned());
    let cache = user_cache().ok_or_else(none)?;
    let scratch = Scratch(cache.join("publish").join(std::process::id().to_string()));
    let failed = |error| Stopped::Machine(format!("cannot write `{}`: {error}", scratch.0.display()));
    write(&scratch.0, packed).map_err(failed)?;
    let options = Options { cache, is_offline: invocation.offline(), is_locked: false };
    Session::open(&scratch.0, options)?.ready()?;
    let project = Project::find(&scratch.0, Some(MANIFEST_FILE))?;
    Ok(whole(invocation, &[Member { project, paths: Vec::new(), path: None }])?)
}

/// `--dry-run`: the archive and what it has.
fn kept(root: &Path, packed: &Packed) -> Result<Output, Stopped> {
    let folder = root.join(ARCHIVES);
    let name = format!("{}-{}.tar.zst", parts(&packed.name).1, packed.version);
    let written = fs::create_dir_all(&folder).and_then(|()| fs::write(folder.join(&name), &packed.archive));
    written.map_err(|error| Stopped::Machine(format!("cannot write `{ARCHIVES}/{name}`: {error}")))?;
    let line = |(path, bytes): (&String, &Vec<u8>)| format!("{:>9}  {path}\n", bytes.len());
    let err = format!("`{ARCHIVES}/{name}` has {} bytes; nothing was published\n", packed.archive.len());
    Ok(Output { err, ..Output::text(packed.files.iter().map(line).collect()) })
}

/// `rt yank`.
pub fn yank(invocation: &Invocation) -> Output {
    shown(invocation, yanked(invocation))
}

fn yanked(invocation: &Invocation) -> Result<Output, Stopped> {
    let given = invocation.arguments.first().map_or("", String::as_str);
    let found = given.rsplit_once('@').filter(|(name, version)| is_name(name) && Version::parse(version).is_some());
    let Some((name, version)) = found else {
        return Err(Stopped::Usage("`rt yank` needs a package with its version, as in `@scope/name@1.0.0`".to_owned()));
    };
    let registry = registry(invocation)?;
    let is_back = invocation.has("--undo");
    account(&registry)?.yank(name, version, !is_back)?;
    let done = if is_back { "can be chosen again" } else { "is not chosen any more; who has it locked keeps it" };
    Ok(Output::note(format!("`{name}` {version} {done}\n")))
}
