//! The folder `.rt/types/` of a project (003 `contracts/project-config.md`): the declarations of the modules `rt:*` and
//! `rtx:*` of the toolchain, which the `paths` of its `tsconfig.json` name.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rtc_syntax::parse::FileKind;

use crate::declarations::declarations;

/// The folder, in a project.
pub const TYPES: &str = ".rt/types";
/// The folder of the experimental modules, in the library and in [`TYPES`].
const EXPERIMENTAL: &str = "rtx";
/// The folder of the others in [`TYPES`].
const STABLE: &str = "rt";
/// The file that a module is.
const MODULE: &str = "mod.ts";

/// The extensions of the files of a module, with what they are.
const SOURCES: [(&str, FileKind); 2] = [("ts", FileKind::Ts), ("tsx", FileKind::Tsx)];

/// The declarations of the file at `path`; nothing for one that is no code or does not compile.
fn declared(path: &Path) -> io::Result<Option<String>> {
    let kind = SOURCES.iter().find(|(extension, _)| path.extension().is_some_and(|given| given == *extension));
    let Some((_, kind)) = kind else { return Ok(None) };
    Ok(declarations(&fs::read_to_string(path)?, *kind))
}

/// The files of a folder and of the ones in it.
fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() { found.extend(files(&path)?) } else { found.push(path) }
    }
    Ok(found)
}

/// The files that the declarations `text` of `file` take names from by a relative path, without an extension.
fn neighbours(file: &Path, text: &str) -> Vec<PathBuf> {
    let folder = file.parent().unwrap_or(Path::new(""));
    let paths = text.split("from \"").skip(1).filter_map(|rest| rest.split('"').next());
    let resolved = paths.filter(|path| path.starts_with('.')).map(|path| {
        let mut place = folder.to_path_buf();
        for step in path.split('/') {
            match step {
                "." => {}
                ".." => {
                    place.pop();
                }
                name => place.push(name),
            }
        }
        place
    });
    resolved.collect()
}

/// Adds to `found` the declarations of the files outside the modules, as those of `web/`, that the ones there take names
/// from.
fn read_reached(library: &Path, out: &Path, found: &mut BTreeMap<PathBuf, String>) -> io::Result<()> {
    let reached = |file: &Path, text: &str| neighbours(file.strip_prefix(out).unwrap_or(file), text);
    let mut waiting: Vec<PathBuf> = found.iter().flat_map(|(file, text)| reached(file, text)).collect();
    while let Some(place) = waiting.pop() {
        let file = out.join(&place).with_extension("d.ts");
        let mut sources = SOURCES.iter().map(|(extension, _)| library.join(&place).with_extension(extension));
        let Some(source) = sources.find(|source| source.is_file()).filter(|_| !found.contains_key(&file)) else {
            continue;
        };
        if let Some(text) = declared(&source)? {
            waiting.extend(reached(&file, &text));
            found.insert(file, text);
        }
    }
    Ok(())
}

/// Adds to `found` the declarations of each module of `library`, by their path in `out`.
fn read(library: &Path, out: &Path, found: &mut BTreeMap<PathBuf, String>) -> io::Result<()> {
    let folders: Vec<PathBuf> = fs::read_dir(library)?.map(|entry| Ok(entry?.path())).collect::<io::Result<_>>()?;
    for folder in folders.into_iter().filter(|folder| folder.join(MODULE).is_file()) {
        let Some(name) = folder.file_name().and_then(|name| name.to_str()) else { continue };
        found.insert(out.join(format!("{name}.d.ts")), format!("export * from \"./{name}/mod\";\n"));
        for file in files(&folder)? {
            let Ok(place) = file.strip_prefix(&folder) else { continue };
            if let Some(text) = declared(&file)? {
                found.insert(out.join(name).join(place.with_extension("d.ts")), text);
            }
        }
    }
    Ok(())
}

/// The declarations of the module with the routes of a program, in [`TYPES`].
const ROUTES: &str = "rt/ui/routes.d.ts";

/// Writes in `project` the declarations of `library`, the `std/` of a toolchain: only those that are not there, and
/// without the ones of another toolchain. `routes` is the module of the program with its routes ([`crate::links::of`]). The program that calls it has a deep stack ([`crate::pool::deep`]).
///
/// # Errors
///
/// A file that cannot be read or written.
pub fn write(project: &Path, library: &Path, routes: Option<&str>) -> io::Result<()> {
    let folder = project.join(TYPES);
    let mut wanted = BTreeMap::new();
    for (modules, name) in [(library.to_path_buf(), STABLE), (library.join(EXPERIMENTAL), EXPERIMENTAL)] {
        let out = folder.join(name);
        if modules.is_dir() {
            let mut found = BTreeMap::new();
            read(&modules, &out, &mut found)?;
            read_reached(&modules, &out, &mut found)?;
            wanted.append(&mut found);
        }
        if out.is_dir() {
            for old in files(&out)?.iter().filter(|file| !wanted.contains_key(*file)) {
                fs::remove_file(old)?;
            }
        }
    }
    if let Some(own) = wanted.get_mut(&folder.join(ROUTES)) {
        *own = routes.and_then(|text| declarations(text, FileKind::Ts)).unwrap_or_else(|| std::mem::take(own));
    }
    for (path, text) in wanted {
        if fs::read(&path).is_ok_and(|given| given == text.as_bytes()) {
            continue;
        }
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        fs::write(&path, text)?;
    }
    Ok(())
}
