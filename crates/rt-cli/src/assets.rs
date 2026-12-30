//! The files that a program serves: made while its code is compiled, then put in the executable or next to it.

use std::io;
use std::path::{Path, PathBuf};

use rt_project::assets::Assets;
use rt_project::pool::Threads;
use rt_project::project::Project;
use rt_project::schema;
use rtc_assets::image::Kept;
use rtc_assets::manifest::manifest;
use rtc_assets::output::{Output, unhashed};
use rtc_assets::section::{Embed, TooLarge, beside, section};
use rtc_cache::{Found, Key, Kind, Store};
use rtc_diag::Code;
use rtc_link::dist::Dist;

use crate::build::{Failure, Settings};

/// Where the program has the files that it serves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Placing {
    /// Where the manifest says.
    #[default]
    Manifest,
    /// All of them in the folder beside it, and no others.
    Beside,
    /// The same, with those of the builds before, which the process that serves meanwhile still needs.
    BesideOthers,
}

/// The list of the files that go to a CDN.
const MANIFEST: &str = "manifest.json";
/// `build.inline_max` when the manifest does not have it.
const INLINE_MAX: usize = 100 << 10;

/// The images that the builds of a project have made, in its cache.
pub(crate) struct KeptImages<'s>(pub &'s Store);

impl KeptImages<'_> {
    fn key(key: &str) -> Key {
        Key(rt_blake3::hash(key.as_bytes()))
    }
}

impl Kept for KeptImages<'_> {
    fn read(&self, key: &str) -> Option<Vec<u8>> {
        match self.0.get(Kind::Asset, &Self::key(key)) {
            Found::Entry(bytes) => Some(bytes),
            _ => None,
        }
    }

    fn write(&self, key: &str, bytes: &[u8]) {
        // The next build makes it again, and this one has it.
        let _ = self.0.put(Kind::Asset, &Self::key(key), bytes);
    }
}

/// The files of a build and where they go.
pub(crate) struct Files {
    outputs: Vec<Output>,
    embed: Embed,
    cdn: Option<String>,
    placing: Placing,
}

impl Files {
    /// Makes what is left of `assets`.
    pub fn made(project: &Project, assets: &Assets, settings: &Settings, store: &Store) -> Result<Self, Failure> {
        let threads = Threads(settings.code.workers.get());
        let images = assets.images(&KeptImages(store), threads).map_err(|(name, error)| {
            Failure::Found(vec![Code::AssetImage.diagnostic(format!("`{name}` cannot be in a page: {error}"))])
        })?;
        let outputs = assets.outputs.iter().cloned().chain(images).collect();
        let (embed, cdn) = (embed(project, settings), settings.cdn.clone());
        Ok(Self { outputs, embed, cdn, placing: settings.placing })
    }

    /// What tells these files from others: their names have the hash of their bytes.
    pub fn described(&self) -> String {
        let names: Vec<&str> = self.outputs.iter().map(|output| output.name.as_str()).collect();
        format!("{names:?} {:?} {:?}", self.embed, self.cdn)
    }

    /// The name of each file, without what changes with its bytes, and how many it has.
    pub fn sizes(&self) -> impl Iterator<Item = (String, u64)> {
        self.outputs.iter().map(|output| (unhashed(&output.name), output.plain.len() as u64))
    }

    /// The name and the content of each file.
    pub fn contents(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.outputs.iter().map(|output| (output.name.as_str(), &*output.plain))
    }

    /// The bytes of `.rt_assets`, none for a program that serves no file.
    pub fn section(&self) -> Result<Vec<u8>, Failure> {
        if self.outputs.is_empty() {
            return Ok(Vec::new());
        }
        section(&self.outputs, self.embed).map_err(|TooLarge| {
            let message = "the assets to embed take more than the 4 GiB that an executable holds";
            Failure::Found(vec![Code::BuildAssetsTooLarge.diagnostic(message)])
        })
    }

    /// Writes the files that are not in the executable, and gives their paths.
    pub fn write(&self, dist: &Dist) -> io::Result<Vec<PathBuf>> {
        let list = self.cdn.as_ref().map(|cdn| manifest(&self.outputs, cdn));
        let beside = beside(&self.outputs, self.embed);
        let files = beside.iter().map(|(name, bytes)| (Path::new(name), *bytes));
        let all: Vec<(&Path, &[u8])> =
            files.chain(list.as_ref().map(|list| (Path::new(MANIFEST), list.as_bytes()))).collect();
        match self.placing {
            Placing::BesideOthers => dist.add_assets(&all)?,
            Placing::Manifest | Placing::Beside => dist.write_assets(&all)?,
        }
        Ok(all.iter().map(|(name, _)| dist.assets().join(name)).collect())
    }
}

/// Where the files go. Those of a CDN are uploaded from the folder, so all of them are there.
fn embed(project: &Project, settings: &Settings) -> Embed {
    match project.manifest.text("build.embed") {
        _ if settings.cdn.is_some() || settings.placing != Placing::Manifest => Embed::None,
        "all" => Embed::All,
        "none" => Embed::None,
        _ => {
            let most = schema::size(project.manifest.text("build.inline_max"));
            Embed::UpTo(most.map_or(INLINE_MAX, |most| usize::try_from(most).unwrap_or(usize::MAX)))
        }
    }
}
