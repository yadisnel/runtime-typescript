//! The text of a module of the browser.

use std::collections::{BTreeMap, HashMap};

use rtc_swc::ast::{
    ExportNamedSpecifier, ExportSpecifier, ImportDecl, ImportNamedSpecifier, ImportPhase, ImportSpecifier, Module,
    ModuleDecl, ModuleExportName, ModuleItem, NamedExport,
};
use rtc_swc::codegen::text_writer::{JsWriter, WriteJs as _};
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::source_map::LineCol;
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{BytePos, DUMMY_SP, SourceMap};
use rtc_syntax::parse::{FileKind, parse_whole};

use crate::link::Chunk;
use crate::unit::loads;
use crate::{Mapping, blocks, parens, privates, rename, tree};

/// The tree of a file of `std/`.
pub(crate) fn parse(text: &str) -> Option<Module> {
    parse_whole(text, FileKind::Ts)
}

/// The text of `chunk`, where the modules of the browser have the names `served` and export `exports`, and where its code
/// comes from.
pub(crate) fn chunk(
    chunk: Chunk,
    served: &[String],
    exports: &[BTreeMap<u32, String>],
    is_release: bool,
) -> (String, Vec<Mapping>) {
    let body = chunk.stmts.into_iter().map(ModuleItem::Stmt).collect();
    let mut module = Module { body, ..Module::default() };
    let imported = chunk.imports.iter().flat_map(|(from, numbers)| numbers.iter().map(move |number| (from, number)));
    let imported: Vec<(u32, &str)> =
        imported.map(|(from, number)| (*number, exports[*from].get(number).map_or("", String::as_str))).collect();
    loads::named(&mut module, served);
    let names = rename::rename(&mut module, &imported, is_release);
    if is_release {
        privates::shorten(&mut module);
        blocks::shorten(&mut module);
    }
    parens::write(&mut module);
    let imports = chunk.before.iter().map(|from| {
        let specifiers = chunk.imports[from]
            .iter()
            .filter_map(|number| Some(import(exports[*from].get(number)?, names.get(number)?)));
        import_from(&served[*from], specifiers.collect())
    });
    let imports: Vec<ModuleItem> = imports.collect();
    let before = imports.len();
    module.body.splice(0..0, imports);
    if !chunk.exports.is_empty() {
        module.body.push(export(&chunk.exports, &names));
    }
    let files: Vec<(usize, usize)> = chunk.files.iter().map(|(file, first)| (*file, first + before)).collect();
    joined(module.body, &files, is_release)
}

/// The text of `body`, where each of `files` begins at a statement. The places of each file count from its own start, so
/// the statements of each one are written apart.
fn joined(mut body: Vec<ModuleItem>, files: &[(usize, usize)], is_release: bool) -> (String, Vec<Mapping>) {
    let mut parts = Vec::new();
    for (file, first) in files.iter().skip(1).rev() {
        parts.push((Some(*file), body.split_off(*first)));
    }
    parts.push((files.first().map(|(file, _)| *file), body));
    let (mut out, mut mappings) = (String::new(), Vec::new());
    for (file, body) in parts.into_iter().rev() {
        if !out.is_empty() && !out.ends_with([';', '\n']) {
            out.push(';');
        }
        let (text, places) = text(&Module { body, ..Module::default() }, is_release);
        if let Some(file) = file {
            add(&mut mappings, &places, (file, &out));
        }
        out.push_str(&text);
    }
    (out, mappings)
}

fn index(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Adds the places of a text of `file` that goes after `before`.
fn add(mappings: &mut Vec<Mapping>, places: &[(BytePos, LineCol)], (file, before): (usize, &str)) {
    let last = before.rsplit('\n').next().unwrap_or_default();
    let (lines, columns) = (index(before.matches('\n').count()), index(last.encode_utf16().count()));
    for (at, LineCol { line, col }) in places.iter().filter(|(at, _)| *at < BytePos::PLACEHOLDER) {
        let column = if *line == 0 { col + columns } else { *col };
        let mapping = Mapping { line: line + lines, column, file, offset: at.0.saturating_sub(1) };
        // The end of a part is where the next one begins, which is what is there.
        if mappings.last().is_some_and(|last| (last.line, last.column) == (mapping.line, mapping.column)) {
            mappings.pop();
        }
        mappings.push(mapping);
    }
}

fn named(name: &str) -> ModuleExportName {
    ModuleExportName::Ident(tree::ident(name))
}

fn import(name: &str, local: &str) -> ImportSpecifier {
    let imported = (name != local).then(|| named(name));
    ImportSpecifier::Named(ImportNamedSpecifier {
        span: DUMMY_SP,
        local: tree::ident(local),
        imported,
        is_type_only: false,
    })
}

fn import_from(file: &str, specifiers: Vec<ImportSpecifier>) -> ModuleItem {
    ModuleItem::ModuleDecl(ModuleDecl::Import(ImportDecl {
        span: DUMMY_SP,
        specifiers,
        src: Box::new(tree::string(&format!("./{file}"))),
        type_only: false,
        with: None,
        phase: ImportPhase::Evaluation,
    }))
}

fn export(exports: &BTreeMap<u32, String>, names: &HashMap<u32, String>) -> ModuleItem {
    let specifiers = exports.iter().filter_map(|(number, name)| {
        let local = names.get(number)?;
        Some(ExportSpecifier::Named(ExportNamedSpecifier {
            span: DUMMY_SP,
            orig: named(local),
            exported: (name != local).then(|| named(name)),
            is_type_only: false,
        }))
    });
    ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(NamedExport {
        span: DUMMY_SP,
        specifiers: specifiers.collect(),
        src: None,
        type_only: false,
        with: None,
    }))
}

/// The text of `module`, and which byte of its file each place comes from.
pub(crate) fn text(module: &Module, is_release: bool) -> (String, Vec<(BytePos, LineCol)>) {
    let map = Lrc::new(SourceMap::default());
    let (mut out, mut places) = (Vec::new(), Vec::new());
    let mut emitter = Emitter {
        cfg: Config::default().with_minify(is_release),
        cm: map.clone(),
        comments: None,
        wr: JsWriter::new(map, "\n", &mut out, Some(&mut places)).omitting_last_semi(is_release),
    };
    // A `Vec` takes all that is written.
    let _ = emitter.emit_module(module).and_then(|()| emitter.wr.commit_pending_semi());
    (String::from_utf8(out).unwrap_or_default(), places)
}
