//! `rt build --static`: the pages of a site and its assets as files, for a host that runs no program.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_project::analysis::{Analysis, place};
use rt_project::project::Project;
use rt_std_assets::serve::FOLDER;
use rtc_cache::Store;
use rtc_comptime::build::Ran;
use rtc_diag::Code;
use rtc_types::ir::ServerFunction;

use crate::args::Invocation;
use crate::assets::Files;
use crate::build::{Failure, Settings};
use crate::stills;

/// The option.
pub(super) const OPTION: &str = "--static";
/// The folder of the site in the one of the builds.
const SITE: &str = "static";
/// The file that a host gives for the address of a folder.
const INDEX: &str = "index.html";
/// The type of the content of a page.
const HTML: &str = "text/html";

/// What was written.
pub struct Written {
    /// The folder of the site.
    pub folder: PathBuf,
    /// How many files the routes have.
    pub pages: usize,
    /// How many assets they use.
    pub assets: usize,
}

/// The server functions of the program, which a site of files cannot call.
///
/// # Errors
///
/// When there are some.
pub fn check(analysis: &Analysis) -> Result<(), Failure> {
    let all = analysis.checked.program.functions.iter().flat_map(|functions| &functions.all);
    let refused = |ServerFunction { file, export, .. }: &ServerFunction| {
        let message = format!("`{export}` runs in a server");
        place(Code::BuildStatic.name(), &message, (analysis.typed[*file], 0, 0), "")
    };
    let found: Vec<_> = all.map(refused).collect();
    if found.is_empty() { Ok(()) } else { Err(Failure::Found(found)) }
}

/// Writes the pages that `ran` made, and the assets. The folder of the project starts empty; one that the person names
/// keeps the other files that it has.
///
/// # Errors
///
/// A page whose address is no path of a file, or a file that cannot be written.
pub fn write(
    invocation: &Invocation,
    (project, analysis): (&Project, &Analysis),
    ran: &[Ran],
    settings: &Settings,
) -> Result<Written, Failure> {
    let mut files: BTreeMap<PathBuf, Vec<u8>> = BTreeMap::new();
    for (address, (info, text)) in stills::made(analysis, ran.iter().flat_map(|ran| &ran.pages))? {
        let is_page = info.headers.iter().any(|(name, value)| name == "content-type" && value.starts_with(HTML));
        let file = file_of(&address, is_page)
            .ok_or_else(|| Failure::Other(format!("no file can have the address `{address}`")))?;
        files.insert(file, text.into_bytes());
    }
    let pages = files.len();
    let made = Files::made(project, &analysis.assets, settings, &Store::new(settings.cache.clone()))?;
    let assets = Path::new(FOLDER.trim_matches('/'));
    files.extend(made.contents().map(|(name, bytes)| (assets.join(name), bytes.to_vec())));
    let own = project.folder.join("dist").join(SITE);
    let folder = invocation.value("--out").map_or(own.clone(), |out| invocation.folder().join(out));
    if folder == own {
        remove(&own).map_err(|error| Failure::io(&own, &error))?;
    }
    for (name, bytes) in &files {
        let path = folder.join(name);
        let made = path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&path, bytes));
        made.map_err(|error| Failure::io(&path, &error))?;
    }
    Ok(Written { folder, pages, assets: files.len() - pages })
}

/// Removes the folder of the last export, if there is one.
fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The file that a host gives for `address`, the encoded path of a page, or of a site file such as `/robots.txt`. A host
/// decodes the path before it looks for the file. Nothing for a path that is not inside the folder of the site.
fn file_of(address: &str, is_page: bool) -> Option<PathBuf> {
    let segments: Vec<&str> = address.strip_prefix('/')?.split('/').filter(|segment| !segment.is_empty()).collect();
    let names: Option<Vec<String>> = segments.into_iter().map(name_of).collect();
    let path: PathBuf = names?.iter().collect();
    Some(if is_page { path.join(INDEX) } else { path })
}

/// The name of a file for the encoded segment `segment`.
fn name_of(segment: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment;
    while let Some((before, after)) = rest.split_once('%') {
        bytes.extend(before.as_bytes());
        bytes.push(u8::from_str_radix(after.get(..2)?, 16).ok()?);
        rest = &after[2..];
    }
    bytes.extend(rest.as_bytes());
    let name = String::from_utf8(bytes).ok()?;
    (name != "." && name != ".." && !name.contains(['/', '\0'])).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_address_has_the_file_that_a_host_gives_for_it() {
        for (address, file) in [
            ("/", "index.html"),
            ("/posts/first", "posts/first/index.html"),
            ("/posts/a%20b", "posts/a b/index.html"),
            ("/posts/%C3%B1", "posts/ñ/index.html"),
            ("/robots.txt", "robots.txt/index.html"),
        ] {
            assert_eq!(file_of(address, true), Some(PathBuf::from(file)), "{address}");
        }
        assert_eq!(file_of("/robots.txt", false), Some(PathBuf::from("robots.txt")));
    }

    #[test]
    fn no_address_leaves_the_folder_of_the_site() {
        for address in ["/..", "/posts/../../a", "/posts/%2e%2e", "/a%2Fb", "/a%00", "/a%zz", "/a%2", "//other/a%2fb"] {
            assert_eq!(file_of(address, true), None, "{address}");
        }
    }
}
