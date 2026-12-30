//! The text of a module of the browser.

use std::collections::{BTreeMap, HashMap};

use rtc_swc::ast::{
    ExportNamedSpecifier, ExportSpecifier, ImportDecl, ImportNamedSpecifier, ImportPhase, ImportSpecifier, Module,
    ModuleDecl, ModuleExportName, ModuleItem, NamedExport,
};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::sync::Lrc;
use rtc_swc::common::{DUMMY_SP, SourceMap};
use rtc_syntax::parse::{FileKind, parse_whole};

use crate::link::Chunk;
use crate::{Code, parens, rename, tree};

/// The tree of a file of `std/`.
pub(crate) fn parse(text: &str) -> Option<Module> {
    parse_whole(text, FileKind::Ts)
}

/// The text of `chunk`, whose imports are of `modules`, which export `exports`.
pub(crate) fn chunk(chunk: Chunk, modules: &[Code], exports: &[BTreeMap<u32, String>], is_release: bool) -> String {
    let body = chunk.stmts.into_iter().map(ModuleItem::Stmt).collect();
    let mut module = Module { body, ..Module::default() };
    let imported = chunk.imports.iter().flat_map(|(from, numbers)| numbers.iter().map(move |number| (from, number)));
    let imported: Vec<(u32, &str)> =
        imported.map(|(from, number)| (*number, exports[*from].get(number).map_or("", String::as_str))).collect();
    let names = rename::rename(&mut module, &imported, is_release);
    parens::write(&mut module);
    let imports = chunk.imports.iter().map(|(from, numbers)| {
        let specifiers =
            numbers.iter().filter_map(|number| Some(import(exports[*from].get(number)?, names.get(number)?)));
        import_from(&modules[*from].name, specifiers.collect())
    });
    let imports: Vec<ModuleItem> = imports.collect();
    module.body.splice(0..0, imports);
    if !chunk.exports.is_empty() {
        module.body.push(export(&chunk.exports, &names));
    }
    text(&module, is_release)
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

fn text(module: &Module, is_release: bool) -> String {
    let map = Lrc::new(SourceMap::default());
    let mut out = Vec::new();
    let mut emitter = Emitter {
        cfg: Config::default().with_minify(is_release),
        cm: map.clone(),
        comments: None,
        wr: JsWriter::new(map, "\n", &mut out, None),
    };
    // A `Vec` takes all that is written.
    let _ = emitter.emit_module(module);
    String::from_utf8(out).unwrap_or_default()
}
