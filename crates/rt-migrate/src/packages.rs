//! The npm packages that the new project still imports, with what takes the place of each one.

use rtc_resolve::npm::alternatives;
use rtc_swc::ast::{ModuleDecl, ModuleItem};

use crate::File;
use crate::report::Report;
use crate::source::read;

/// The packages of the frameworks, whose parts have their own reasons in the report.
const FRAMEWORKS: [&str; 5] = ["express", "next", "react", "react-dom", "@remix-run"];
/// The starts of the specifiers that name no package: a file, an alias of a folder and a module of rt or of Node.js.
const OTHERS: [&str; 8] = [".", "/", "@/", "~", "#", "rt:", "c:", "crate:"];
const NODE: &str = "node:";
/// What to do without a module of rt for a package.
const NOTHING: &str = "rt has no module for it: look for a package of the registry of rt, or call a crate (`crate:`) or a \
                       C library (`c:`)";

/// Adds to the report the packages that `files` import.
pub fn list(files: &[File], report: &mut Report) {
    for file in files {
        let Some(module) = read(file) else { continue };
        let sources = module.ast.body.iter().filter_map(|item| match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(own)) => Some(own.src.as_ref()),
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(own)) => own.src.as_deref(),
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(own)) => Some(own.src.as_ref()),
            _ => None,
        });
        for source in sources {
            let specifier = source.value.to_string_lossy();
            if let Some(name) = package(&specifier) {
                let instead = alternatives(name).map(|list| format!("use {}", list.join(" or ")));
                report.package(name, &file.path, instead.unwrap_or_else(|| NOTHING.to_owned()));
            }
        }
    }
}

/// The package of a specifier; none when it names something else, or the framework of the old project.
fn package(specifier: &str) -> Option<&str> {
    if specifier.starts_with(NODE) || OTHERS.iter().any(|start| specifier.starts_with(start)) {
        return None;
    }
    let mut ends = specifier.match_indices('/').map(|(at, _)| at);
    let first = ends.next().unwrap_or(specifier.len());
    if FRAMEWORKS.contains(&&specifier[..first]) {
        return None;
    }
    let end = if specifier.starts_with('@') { ends.next().unwrap_or(specifier.len()) } else { first };
    Some(&specifier[..end])
}

#[cfg(test)]
mod tests {
    use super::package;

    #[test]
    fn a_package_has_the_name_of_its_folder() {
        for (specifier, name) in
            [("zod", "zod"), ("date-fns/format", "date-fns"), ("@aws-sdk/client-s3/a", "@aws-sdk/client-s3")]
        {
            assert_eq!(package(specifier), Some(name));
        }
        for other in
            ["./a", "@/lib/a", "~/lib/a", "rt:http", "node:fs", "next/link", "@remix-run/react", "react", "c:z"]
        {
            assert_eq!(package(other), None, "{other}");
        }
    }
}
