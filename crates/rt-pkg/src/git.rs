//! The packages of git repositories: `git` fetches them to the cache of the user, and rt reads the files of
//! a commit. No hook or filter of the repository runs.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use rtc_diag::Code;

use crate::archive::{CHECKSUM, Files, Links, check, checksum, untar};
use crate::trouble::Trouble;
use crate::wanted::Reference;

/// The ways to reach a repository; the others of git run programs.
const PROTOCOLS: &str = "https:http:ssh:git:file";
/// The variables that a hook of git leaves, which point to the repository of the hook.
const INHERITED: [&str; 4] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY"];

/// The repositories in the cache of the user.
#[derive(Clone, Debug)]
pub struct Repositories {
    cache: PathBuf,
    is_offline: bool,
}

fn failed(address: &str, why: impl std::fmt::Display) -> Trouble {
    Trouble::of(Code::DepSource, format!("cannot read the git repository `{address}`: {why}"))
}

/// Whether an address names a program of git that reaches the repository: `<program>::<address>`.
fn is_of_program(address: &str) -> bool {
    let is_name = |name: &str| name.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    address.split_once("::").is_some_and(|(before, _)| is_name(before))
}

/// Runs git in a repository of the cache and gives what it prints.
fn git(folder: &Path, arguments: &[&str]) -> Result<Vec<u8>, String> {
    let mut command = Command::new("git");
    command.arg("--git-dir").arg(folder);
    run(command, arguments)
}

/// A commit as a tar. The filters and the attributes of the person or of the machine would change its files, and then
/// its checksum. So would `export-subst`, which writes in a file the branches and the tags that the copy has of the commit.
fn archive(folder: &Path, commit: &str) -> Result<Vec<u8>, String> {
    let info = folder.join("info");
    let written = fs::create_dir_all(&info).and_then(|()| fs::write(info.join("attributes"), "* -export-subst\n"));
    written.map_err(|error| format!("cannot write in the cache: {error}"))?;
    let mut command = Command::new("git");
    command.arg("--git-dir").arg(folder).args(["-c", "core.attributesFile=/dev/null"]);
    command.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_SYSTEM", "/dev/null").env("GIT_ATTR_NOSYSTEM", "1");
    run(command, &["archive", "--format=tar", commit])
}

/// The files of a folder of a repository that are not as in a commit, with those that git does not know, by their paths
/// from the folder.
///
/// # Errors
///
/// When the folder is in no repository, or the repository does not have the commit.
pub(crate) fn changed(folder: &Path, reference: &str) -> Result<Vec<String>, String> {
    let here = |arguments: &[&str]| {
        let mut command = Command::new("git");
        command.arg("-C").arg(folder);
        run(command, arguments)
    };
    here(&["rev-parse", "--git-dir"])?;
    let wanted = format!("{reference}^{{commit}}");
    let found = here(&["rev-parse", "--verify", "--quiet", "--end-of-options", &wanted]);
    let commit = found.map_err(|_| format!("the repository has no commit `{reference}`"))?;
    let commit = String::from_utf8_lossy(&commit).trim().to_owned();
    let mut names = here(&["diff", "--name-only", "--no-renames", "--no-ext-diff", "--relative", "-z", &commit, "--"])?;
    names.extend(here(&["ls-files", "--others", "--exclude-standard", "-z"])?);
    let names = names.split(|byte| *byte == 0).filter(|name| !name.is_empty());
    Ok(names.map(|name| String::from_utf8_lossy(name).into_owned()).collect())
}

fn run(mut command: Command, arguments: &[&str]) -> Result<Vec<u8>, String> {
    command.args(["-c", "core.autocrlf=false", "-c", "core.hooksPath=/dev/null"]);
    for name in INHERITED {
        command.env_remove(name);
    }
    command.env("GIT_ALLOW_PROTOCOL", PROTOCOLS).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    let output = command.args(arguments).output().map_err(|error| format!("cannot run `git`: {error}"))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

/// Whether a text is the whole name of a commit.
fn is_commit(text: &str) -> bool {
    text.len() >= 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Repositories {
    /// The repositories of a cache; with `is_offline`, only what is there.
    #[must_use]
    pub const fn new(cache: PathBuf, is_offline: bool) -> Self {
        Self { cache, is_offline }
    }

    /// The copy of a repository, made if it is not there.
    fn copy(&self, address: &str) -> Result<PathBuf, Trouble> {
        if address.starts_with('-') || is_of_program(address) {
            return Err(failed(address, "it is not the address of a repository"));
        }
        let folder = self.cache.join("git").join(&checksum(address.as_bytes())[CHECKSUM.len()..]);
        if !folder.join("HEAD").is_file() {
            if self.is_offline {
                return Err(failed(address, "it is not in the cache, and `--offline` was given"));
            }
            let made: io::Result<()> = fs::create_dir_all(&folder);
            made.map_err(|error| failed(address, error))?;
            git(&folder, &["init", "--bare", "--quiet"]).map_err(|why| failed(address, why))?;
        }
        Ok(folder)
    }

    /// The commit that a reference names now in the repository.
    ///
    /// # Errors
    ///
    /// When the repository does not answer or does not have it.
    pub fn commit(&self, address: &str, reference: &Reference) -> Result<String, Trouble> {
        let folder = self.copy(address)?;
        let (from, name) = match reference {
            Reference::Head => ("HEAD".to_owned(), "head".to_owned()),
            Reference::Tag(tag) => (format!("refs/tags/{tag}"), format!("tags/{tag}")),
            Reference::Branch(branch) => (format!("refs/heads/{branch}"), format!("heads/{branch}")),
            Reference::Revision(revision) => return self.revision(address, &folder, revision),
        };
        let kept = format!("refs/rt/{name}");
        if !self.is_offline {
            let wanted = format!("+{from}:{kept}");
            git(&folder, &["fetch", "--quiet", "--no-tags", "--depth=1", "--", address, &wanted])
                .map_err(|why| failed(address, why))?;
        }
        self.named(address, &folder, &kept)
    }

    /// The commit of a revision, which may be the start of its name.
    fn revision(&self, address: &str, folder: &Path, revision: &str) -> Result<String, Trouble> {
        if !revision.bytes().all(|b| b.is_ascii_hexdigit()) || revision.len() < 7 {
            return Err(failed(
                address,
                format!("`{revision}` is not the name of a commit, or has fewer than 7 digits"),
            ));
        }
        self.named(address, folder, revision)
            .or_else(|missing| if self.is_offline { Err(missing) } else { self.fetch(address, folder, revision) })
    }

    /// Fetches a commit: by its name when the server lets it, and with everything else when it does not.
    fn fetch(&self, address: &str, folder: &Path, revision: &str) -> Result<String, Trouble> {
        let alone = ["fetch", "--quiet", "--no-tags", "--depth=1", "--", address, revision];
        if !is_commit(revision) || git(folder, &alone).is_err() {
            let shallow = folder.join("shallow").is_file();
            let depth: &[&str] = if shallow { &["--unshallow"] } else { &[] };
            let refs = ["--", address, "+refs/heads/*:refs/rt/heads/*", "+refs/tags/*:refs/rt/tags/*"];
            git(folder, &[&["fetch", "--quiet", "--no-tags"], depth, &refs].concat())
                .map_err(|why| failed(address, why))?;
        }
        self.named(address, folder, revision)
    }

    /// The whole name of the commit that is in the copy.
    fn named(&self, address: &str, folder: &Path, name: &str) -> Result<String, Trouble> {
        let wanted = format!("{name}^{{commit}}");
        let found = git(folder, &["rev-parse", "--verify", "--quiet", "--end-of-options", &wanted]);
        let shown = name.trim_start_matches("refs/rt/");
        let missing = || {
            let hint = if self.is_offline { ", and `--offline` was given" } else { "" };
            failed(address, format!("it does not have `{shown}`{hint}"))
        };
        let text = String::from_utf8(found.map_err(|_| missing())?).map_err(|_| missing())?;
        Some(text.trim().to_owned()).filter(|commit| is_commit(commit)).ok_or_else(missing)
    }

    /// The files of a commit.
    ///
    /// # Errors
    ///
    /// When the commit cannot be fetched, or its files cannot be a package.
    pub fn files(&self, address: &str, commit: &str) -> Result<Files, Trouble> {
        let folder = self.copy(address)?;
        let commit = self.revision(address, &folder, commit)?;
        let tar = archive(&folder, &commit).map_err(|why| failed(address, why))?;
        let files = untar(&tar, Links::Skipped).and_then(|files| check(&files).map(|()| files));
        files.map_err(|why| Trouble::of(Code::DepArchive, format!("the git repository `{address}` {why}")))
    }
}
