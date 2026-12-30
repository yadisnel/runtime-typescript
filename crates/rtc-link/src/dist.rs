//! The files of `dist/` (FR-007).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Component, Path, PathBuf};

use rt_link::Debug;

use crate::link::Linked;

/// The mode of the executable: anyone runs it, its owner changes it.
const EXECUTABLE_MODE: u32 = 0o755;

/// What a build does with the symbols and the debugging information (FR-008). The tables of `.rt_lines` always stay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebugInfo {
    /// They stay in the executable.
    #[default]
    Keep,
    /// `--strip`: they are left out.
    Strip,
    /// `--split-debuginfo`: they go to `dist/<name>.debug`, also with `--strip`.
    Split,
}

impl DebugInfo {
    /// The choice of the two options.
    #[must_use]
    pub const fn of(strip: bool, split: bool) -> Self {
        match (strip, split) {
            (_, true) => Self::Split,
            (true, false) => Self::Strip,
            (false, false) => Self::Keep,
        }
    }

    /// What the linker does, with the name of [`Dist::debug_name`].
    #[must_use]
    pub const fn option(self, name: &str) -> Debug<'_> {
        match self {
            Self::Keep => Debug::Keep,
            Self::Strip => Debug::Strip,
            Self::Split => Debug::Split(name),
        }
    }
}

/// The files of one application in a folder.
#[derive(Clone, Debug)]
pub struct Dist {
    folder: PathBuf,
    name: String,
}

impl Dist {
    /// The files of the application `name` in `folder`, which is `dist/` of the project.
    #[must_use]
    pub fn new(folder: impl Into<PathBuf>, name: impl Into<String>) -> Self {
        Self { folder: folder.into(), name: name.into() }
    }

    fn file(&self, suffix: &str) -> PathBuf {
        self.folder.join(format!("{}{suffix}", self.name))
    }

    /// The executable.
    #[must_use]
    pub fn executable(&self) -> PathBuf {
        self.file("")
    }

    /// The folder of the assets that are not inside the executable (D-012).
    #[must_use]
    pub fn assets(&self) -> PathBuf {
        self.file(".assets")
    }

    /// The debug information that `--split-debuginfo` takes out.
    #[must_use]
    pub fn debug(&self) -> PathBuf {
        self.file(".debug")
    }

    /// The bill of materials.
    #[must_use]
    pub fn sbom(&self) -> PathBuf {
        self.file(".cdx.json")
    }

    /// The manifest.
    #[must_use]
    pub fn manifest(&self) -> PathBuf {
        self.folder.join("build.json")
    }

    /// The files that [`write`](Self::write) leaves.
    #[must_use]
    pub fn written(&self) -> Vec<PathBuf> {
        let all = [self.executable(), self.debug(), self.manifest(), self.sbom()];
        all.into_iter().filter(|path| path.is_file()).collect()
    }

    /// The name of [`Dist::debug`], which the executable says to the debuggers.
    #[must_use]
    pub fn debug_name(&self) -> String {
        format!("{}.debug", self.name)
    }

    /// Writes what a link gave, with its bill of materials.
    ///
    /// # Errors
    ///
    /// The error of the file system, with the path.
    pub fn write(&self, linked: &Linked, sbom: &str) -> io::Result<()> {
        self.write_debug(linked.debug.as_deref())?;
        self.write_executable(&linked.executable)?;
        self.write_descriptions(&linked.manifest, sbom)
    }

    /// Writes the executable. A program that runs from the old file goes on with it.
    ///
    /// # Errors
    ///
    /// The error of the file system, with the path.
    pub fn write_executable(&self, bytes: &[u8]) -> io::Result<()> {
        replace(&self.executable(), bytes, Some(EXECUTABLE_MODE))
    }

    /// Writes the manifest and the bill of materials.
    ///
    /// # Errors
    ///
    /// The error of the file system, with the path.
    pub fn write_descriptions(&self, manifest: &str, sbom: &str) -> io::Result<()> {
        replace(&self.manifest(), manifest.as_bytes(), None)?;
        replace(&self.sbom(), sbom.as_bytes(), None)
    }

    /// Writes the separate debug information, or removes the one of an earlier build when there is none.
    ///
    /// # Errors
    ///
    /// The error of the file system, with the path.
    pub fn write_debug(&self, bytes: Option<&[u8]>) -> io::Result<()> {
        match bytes {
            Some(bytes) => replace(&self.debug(), bytes, None),
            None => absent(&self.debug(), fs::remove_file(self.debug())),
        }
    }

    /// Leaves in the assets folder exactly `assets`, each a path inside it and its bytes; without assets there is no
    /// folder.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::InvalidInput`] for a path that leaves the folder, or the error of the file system with the path.
    pub fn write_assets(&self, assets: &[(&Path, &[u8])]) -> io::Result<()> {
        let folder = self.assets();
        if assets.is_empty() {
            return absent(&folder, fs::remove_dir_all(&folder));
        }
        self.add_assets(assets)?;
        let wanted: BTreeSet<PathBuf> = assets.iter().map(|(path, _)| folder.join(path)).collect();
        remove_others(&folder, &wanted)
    }

    /// Writes `assets` in the assets folder and leaves there what other builds wrote, which a program that runs may
    /// still serve.
    ///
    /// # Errors
    ///
    /// Those of [`Dist::write_assets`].
    pub fn add_assets(&self, assets: &[(&Path, &[u8])]) -> io::Result<()> {
        let folder = self.assets();
        for (path, _) in assets {
            if !path.components().all(|part| matches!(part, Component::Normal(_))) {
                let message = format!("the asset `{}` is not inside the folder of the assets", path.display());
                return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
            }
        }
        assets.iter().try_for_each(|(path, bytes)| replace(&folder.join(path), bytes, None))
    }
}

/// `error` with the path it is about.
fn at(path: &Path) -> impl FnOnce(io::Error) -> io::Error {
    move |error| io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// The result of removing something that may not be there.
fn absent(path: &Path, removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(path)(error)),
        _ => Ok(()),
    }
}

/// Writes a file next to its place and renames it, so nobody reads half of it.
fn replace(path: &Path, bytes: &[u8], mode: Option<u32>) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder).map_err(at(folder))?;
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = folder.join(name);
    let write = || {
        fs::write(&temporary, bytes)?;
        if let Some(mode) = mode {
            fs::set_permissions(&temporary, fs::Permissions::from_mode(mode))?;
        }
        fs::rename(&temporary, path)
    };
    write().map_err(|error| {
        // The error that matters is the first one; the temporary file may not exist.
        let _ = fs::remove_file(&temporary);
        at(path)(error)
    })
}

/// Removes the files under `folder` that are not in `wanted`, and the folders left empty.
fn remove_others(folder: &Path, wanted: &BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder).map_err(at(folder))? {
        let entry = entry.map_err(at(folder))?;
        let path = entry.path();
        if entry.file_type().map_err(at(&path))?.is_dir() {
            if wanted.iter().any(|file| file.starts_with(&path)) {
                remove_others(&path, wanted)?;
            } else {
                fs::remove_dir_all(&path).map_err(at(&path))?;
            }
        } else if !wanted.contains(&path) {
            fs::remove_file(&path).map_err(at(&path))?;
        }
    }
    Ok(())
}
