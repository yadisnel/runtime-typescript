//! The conversion of a project of Next.js with the App Router. Each page and each route goes to its file of
//! `src/routes/`, and the functions of each file are converted where they are.

mod convert;
mod elements;
mod island;
mod names;
mod parts;
mod places;
mod server;
mod statements;
mod values;

use std::collections::{HashMap, HashSet};

use crate::place::{moved, specifier};
use crate::report::Report;
use crate::source::{Read, read, words};
use crate::tidy::{own_type, tidy, unused_imports};
use crate::{File, Migrated};
use convert::Converter;
use names::{Directive, Names, directive};
use places::{Place, placed};

/// Converts the TypeScript files of a project of Next.js, by their paths from its root.
#[must_use]
pub fn migrate(files: &[File]) -> Migrated {
    let modules: Vec<Read<'_>> = files.iter().filter_map(read).collect();
    let paths: HashMap<&str, usize> = modules.iter().enumerate().map(|(at, module)| (module.path, at)).collect();
    let is_server = |module: &Read<'_>| matches!(directive(&module.ast), Some((Directive::Server, _)));
    let places: Vec<Place> = modules.iter().map(|module| placed(module.path, is_server(module))).collect();
    let names: Vec<Names> = modules.iter().map(|module| Names::of(module.path, &module.ast, &paths)).collect();
    let mut report = Report::default();
    let mut out: Vec<File> = Vec::new();
    for (at, module) in modules.iter().enumerate() {
        let of_actions = names[at].files.iter().filter(|(_, file)| is_server(&modules[**file]));
        let actions = of_actions.map(|(name, _)| name.clone()).collect();
        let converter = Converter::new(module, &names[at], &places[at], actions);
        out.push(converted(converter, &places, &mut report));
    }
    for file in files.iter().filter(|file| !paths.contains_key(file.path.as_str())) {
        report.left_whole(&file.path, "it has a syntax error");
        out.push(file.clone());
    }
    out.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    let assets = names.iter().flat_map(|names| &names.assets);
    let copies = assets.map(|(_, path)| (path.clone(), moved(path))).collect();
    Migrated { files: out, port: None, copies, report }
}

/// A file with its changes made, at its new place.
fn converted(mut converter: Converter<'_>, places: &[Place], report: &mut Report) -> File {
    let (module, place) = (converter.read, converter.place);
    let before = report.counts();
    if let Some(why) = place.left {
        report.left_whole(module.path, why);
        converter.leave();
    } else {
        converter.convert(report);
        if report.counts() == before && module.path != place.path {
            report.converted(module.path, format!("the file, to `{}`", place.path));
        }
    }
    for (at, file) in &converter.names.specifiers {
        converter.edits.replace(at.clone(), format!("\"{}\"", specifier(&place.path, &places[*file].path)));
    }
    for (at, file) in &converter.names.assets {
        converter.edits.replace(at.clone(), format!("\"{}\"", specifier(&place.path, &moved(file))));
    }
    let made = converter.edits.made(module.text, 0..module.text.len());
    let text = made.unwrap_or_else(|| {
        report.left_whole(module.path, "two changes are at the same place");
        module.text.to_owned()
    });
    let original = File { path: module.path.to_owned(), text: module.text.to_owned() };
    tidy(File { path: place.path.clone(), text }, &types(module), &unused_imports(&original))
}

/// The types of a module that only its own code names.
fn types(module: &Read<'_>) -> HashSet<String> {
    let words = words(module.text, &module.ast, &module.comments);
    let own = module.ast.body.iter().filter_map(own_type);
    own.filter(|name| words.get(name).is_some_and(|count| *count > 1)).collect()
}
