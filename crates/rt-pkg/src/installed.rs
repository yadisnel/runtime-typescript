//! The versions of rt that a person has: each one in `~/.rt/<version>/`, and `~/.rt/bin/rt`, a link to the
//! one in use. The version that was in use before is kept, and `rt upgrade --rollback` goes back to it.

use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::{fs, process};

use rt_http_proto::http1::Request;
use rt_names::CLI;

use crate::archive::Files;
use crate::http::Client;
use crate::release::{Key, MANIFEST, MAX_ARCHIVE, MAX_MANIFEST, Manifest, PROGRAMS, SIGNATURE};
use crate::version::Version;

/// The tag of the last build of the channel `nightly`.
const NIGHTLY: &str = "nightly";
/// The file with the version that was in use before.
const PREVIOUS: &str = "previous";
/// The permissions of a program.
const PROGRAM_MODE: u32 = 0o755;

/// Which release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    /// The last one of the channel `stable`.
    Stable,
    /// The last one of the channel `nightly`.
    Nightly,
    /// The one of a version.
    Version(String),
}

/// Where the releases are and who signs them.
#[derive(Debug)]
pub struct Source<'a> {
    /// The address, without a `/` at the end.
    pub address: &'a str,
    /// The keys.
    pub keys: &'a [Key],
}

/// Why nothing was done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// What was asked cannot be done.
    Refused(String),
    /// The network or the disk failed.
    Machine(String),
}

/// The folder with the versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    folder: PathBuf,
}

/// Turns the error of a file into a failure.
fn on<T>(path: &Path, done: io::Result<T>) -> Result<T, Failure> {
    done.map_err(|error| Failure::Machine(format!("`{}`: {error}", path.display())))
}

impl Source<'_> {
    /// The address of a file of a release.
    fn at(&self, which: &Which, file: &str) -> String {
        match which {
            Which::Stable => format!("{}/latest/download/{file}", self.address),
            Which::Nightly => format!("{}/download/{NIGHTLY}/{file}", self.address),
            Which::Version(version) => format!("{}/download/v{version}/{file}", self.address),
        }
    }

    fn get(&self, client: &mut Client, which: &Which, file: &str, most: usize) -> Result<Vec<u8>, Failure> {
        let address = self.at(which, file);
        let request =
            Request { method: "GET".to_owned(), target: String::new(), headers: Vec::new(), body: Vec::new() };
        let answer = client.send(&address, &request, most).map_err(Failure::Machine)?;
        match (answer.status, which) {
            (200, _) => Ok(answer.body),
            (404, Which::Version(version)) => Err(Failure::Refused(format!("there is no release {version}"))),
            (404, _) => Err(Failure::Refused("there is no release in the channel".to_owned())),
            (status, _) => Err(Failure::Machine(format!("`{address}` answered {status}"))),
        }
    }

    /// The manifest of a release, checked.
    ///
    /// # Errors
    ///
    /// When there is no such release, it cannot be read or its signature is wrong.
    pub fn manifest(&self, client: &mut Client, which: &Which) -> Result<Manifest, Failure> {
        let text = self.get(client, which, MANIFEST, MAX_MANIFEST)?;
        let signature = self.get(client, which, SIGNATURE, MAX_MANIFEST)?;
        let manifest = Manifest::verified(&text, &signature, self.keys).map_err(Failure::Refused)?;
        match which {
            Which::Version(version) if *version != manifest.version => {
                Err(Failure::Refused(format!("the release {version} has the manifest of {}", manifest.version)))
            }
            _ => Ok(manifest),
        }
    }

    /// The files of a release for a host, checked.
    ///
    /// # Errors
    ///
    /// When the release has nothing for the host, or what it has is not what the manifest says.
    pub fn files(&self, client: &mut Client, manifest: &Manifest, host: &str) -> Result<Files, Failure> {
        let missing = || Failure::Refused(format!("the release {} has nothing for {host}", manifest.version));
        let archive = manifest.archive(host).ok_or_else(missing)?;
        // From the place of the version: the one of a channel may have another release by now.
        let which = Which::Version(manifest.version.clone());
        let bytes = self.get(client, &which, &archive.name, MAX_ARCHIVE)?;
        archive.unpack(&bytes).map_err(Failure::Refused)
    }
}

/// Whether the release of a channel goes before the version in use, which only `--version` installs.
#[must_use]
pub fn is_older(manifest: &Manifest, current: &str) -> bool {
    match (Version::parse(&manifest.version), Version::parse(current)) {
        (Some(offered), Some(current)) => offered < current,
        _ => false,
    }
}

/// What an upgrade did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// The version asked for is the one in use.
    Same(String),
    /// The files of the version in use are those of its release again.
    Again(String),
    /// Another version is in use; the one before is kept.
    Changed {
        /// The one in use until now.
        from: String,
        /// The one in use now.
        to: String,
    },
}

impl Home {
    /// The folder that holds the version whose folder is `toolchain`.
    ///
    /// # Errors
    ///
    /// When `install.sh` did not put it there.
    pub fn of(toolchain: &Path) -> Result<Self, Failure> {
        let folder = toolchain.parent().map(Path::to_path_buf).unwrap_or_default();
        let home = Self { folder };
        if home.current().is_some() {
            return Ok(home);
        }
        let place = toolchain.display();
        Err(Failure::Refused(format!("`{place}` was not installed by `install.sh`, so rt cannot change its version")))
    }

    fn link(&self) -> PathBuf {
        self.folder.join(PROGRAMS).join(CLI)
    }

    /// The version in use.
    #[must_use]
    pub fn current(&self) -> Option<String> {
        let target = fs::read_link(self.link()).ok()?;
        let version = target.ancestors().nth(2)?.file_name()?.to_str()?;
        Version::parse(version).map(|_| version.to_owned())
    }

    /// The version that was in use before.
    #[must_use]
    pub fn previous(&self) -> Option<String> {
        let version = fs::read_to_string(self.folder.join(PREVIOUS)).ok()?;
        Some(version.trim().to_owned()).filter(|version| self.has(version))
    }

    /// Whether a version is installed.
    #[must_use]
    pub fn has(&self, version: &str) -> bool {
        Version::parse(version).is_some() && self.folder.join(version).join(PROGRAMS).join(CLI).is_file()
    }

    /// Writes the files of a version. Its folder appears with everything in it, or it does not appear.
    ///
    /// # Errors
    ///
    /// When a file cannot be written.
    pub fn add(&self, version: &str, files: &Files) -> Result<(), Failure> {
        let hidden = |name: &str| self.folder.join(format!(".{name}-{}", process::id()));
        let (new, old) = (hidden("new"), hidden("old"));
        let done = write(&new, files).and_then(|()| Self::exchange(&new, &old, &self.folder.join(version)));
        for left in [new, old] {
            if left.exists() {
                on(&left, fs::remove_dir_all(&left))?;
            }
        }
        done
    }

    /// Puts the folder `new` in a `place`, whose files go to `old` and come back when that fails.
    fn exchange(new: &Path, old: &Path, place: &Path) -> Result<(), Failure> {
        let has_files = place.exists();
        if has_files {
            on(place, fs::rename(place, old))?;
        }
        let done = on(place, fs::rename(new, place));
        if has_files && done.is_err() {
            on(place, fs::rename(old, place))?;
        }
        done
    }

    /// Uses a version that is installed, and keeps the name of the one in use until now.
    ///
    /// # Errors
    ///
    /// When the link or the file with the name cannot be written.
    pub fn switch(&self, version: &str) -> Result<(), Failure> {
        let (link, new) = (self.link(), self.folder.join(PROGRAMS).join(format!(".{CLI}-{}", process::id())));
        let before = self.current().filter(|before| before != version);
        on(&new, symlink(Path::new("..").join(version).join(PROGRAMS).join(CLI), &new))?;
        // The rename changes the link at once: there is always an `rt`.
        on(&link, fs::rename(&new, &link))?;
        let path = self.folder.join(PREVIOUS);
        before.map_or(Ok(()), |before| on(&path, fs::write(&path, before + "\n")))
    }
}

impl Home {
    /// Installs a release unless it is here already, and uses it.
    ///
    /// # Errors
    ///
    /// When the release is not to be trusted, a channel offers one older than the one in use, or the network or the disk
    /// fail. The version in use stays the same.
    pub fn upgrade(
        &self,
        client: &mut Client,
        source: &Source<'_>,
        which: &Which,
        host: &str,
    ) -> Result<Done, Failure> {
        let from = self.current().unwrap_or_default();
        if let Which::Version(version) = which
            && self.has(version)
        {
            return self.changed(from, version);
        }
        let manifest = source.manifest(client, which)?;
        if !matches!(which, Which::Version(_)) && is_older(&manifest, &from) {
            let offered = &manifest.version;
            let why =
                format!("the channel has {offered}, which is older than {from}; `--version {offered}` installs it");
            return Err(Failure::Refused(why));
        }
        if !self.has(&manifest.version) {
            self.add(&manifest.version, &source.files(client, &manifest, host)?)?;
        }
        self.changed(from, &manifest.version)
    }

    /// Installs the version in use again, over its files.
    ///
    /// # Errors
    ///
    /// When its release is not there or is not to be trusted, or the network or the disk fail. The files stay the same.
    pub fn reinstall(&self, client: &mut Client, source: &Source<'_>, host: &str) -> Result<Done, Failure> {
        let version = self.current().unwrap_or_default();
        let manifest = source.manifest(client, &Which::Version(version.clone()))?;
        self.add(&version, &source.files(client, &manifest, host)?)?;
        Ok(Done::Again(version))
    }

    /// Goes back to the version that was in use before.
    ///
    /// # Errors
    ///
    /// When there is none.
    pub fn roll_back(&self) -> Result<Done, Failure> {
        let missing = || Failure::Refused("there is no version to go back to".to_owned());
        let version = self.previous().ok_or_else(missing)?;
        self.changed(self.current().unwrap_or_default(), &version)
    }

    fn changed(&self, from: String, to: &str) -> Result<Done, Failure> {
        if from == to {
            return Ok(Done::Same(from));
        }
        self.switch(to)?;
        Ok(Done::Changed { from, to: to.to_owned() })
    }
}

/// Writes some files in a folder that does not exist.
fn write(folder: &Path, files: &Files) -> Result<(), Failure> {
    for (path, content) in files {
        let place = folder.join(path);
        let parent = place.parent().unwrap_or(folder);
        on(parent, fs::create_dir_all(parent))?;
        on(&place, fs::write(&place, content))?;
        if path.starts_with(PROGRAMS) {
            on(&place, fs::set_permissions(&place, fs::Permissions::from_mode(PROGRAM_MODE)))?;
        }
    }
    Ok(())
}
