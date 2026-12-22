//! Module hashes (006 FR-014): a module's hash is BLAKE3 over its bytes, the interface hashes of the modules it
//! imports, in import order, and the compiler options that affect it (018). The interface of a module is what an
//! importer's types can see: its text printed back without comments, with the body of every function or method whose
//! return type is written emptied, the initializer of every variable whose type is written left out, constructor bodies
//! emptied and loose top-level statements dropped. What a type is inferred from stays, so a change that may change a
//! type changes the interface.

use rtc_swc::ast::{ClassMember, Decl, DefaultDecl, Function, Module, ModuleDecl, ModuleItem, Pat, Stmt};
use rtc_swc::codegen::text_writer::JsWriter;
use rtc_swc::codegen::{Config, Emitter};
use rtc_swc::common::SourceMap;
use rtc_swc::common::sync::Lrc;

use crate::graph::{Graph, GraphModule};

/// The domain of interface hashes, so that no interface hash equals a module hash.
const INTERFACE: &[u8] = b"rt interface 1\0";
/// The domain of module hashes.
const MODULE: &[u8] = b"rt module 1\0";
/// What an unresolved import contributes.
const UNRESOLVED: [u8; 32] = [0; 32];

/// The interface hash of a module; a module without a syntax tree (an asset, or a file that does not parse) is its bytes.
#[must_use]
pub fn interface_hash(module: &GraphModule) -> [u8; 32] {
    let Some(program) = &module.program else { return rt_blake3::hash(&module.source) };
    let mut hasher = rt_blake3::Hasher::new();
    hasher.update(INTERFACE);
    hasher.update(&print(&interface(program)));
    let mut out = [0; 32];
    hasher.finalize(&mut out);
    out
}

/// The hash of every module of the graph, by id, with the compiler options `options`.
#[must_use]
pub fn module_hashes(graph: &Graph, options: &[u8]) -> Vec<[u8; 32]> {
    let interfaces: Vec<[u8; 32]> = graph.modules.iter().map(interface_hash).collect();
    graph
        .modules
        .iter()
        .map(|module| {
            let mut hasher = rt_blake3::Hasher::new();
            hasher.update(MODULE);
            hasher.update(&(module.source.len() as u64).to_le_bytes());
            hasher.update(&module.source);
            for edge in &module.imports {
                hasher.update(edge.target.map_or(&UNRESOLVED, |t| &interfaces[t]));
            }
            hasher.update(&(options.len() as u64).to_le_bytes());
            hasher.update(options);
            let mut out = [0; 32];
            hasher.finalize(&mut out);
            out
        })
        .collect()
}

/// The module reduced to its interface: what an importer needs to be checked. What stays keeps its place in the file.
#[must_use]
pub fn interface(program: &Module) -> Module {
    let mut module = program.clone();
    module.body.retain(|item| !matches!(item, ModuleItem::Stmt(stmt) if !matches!(stmt, Stmt::Decl(_))));
    for item in &mut module.body {
        match item {
            ModuleItem::Stmt(Stmt::Decl(decl))
            | ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(rtc_swc::ast::ExportDecl { decl, .. })) => {
                reduce_decl(decl);
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &mut export.decl {
                DefaultDecl::Fn(f) => reduce_function(&mut f.function),
                DefaultDecl::Class(c) => reduce_class(&mut c.class.body),
                DefaultDecl::TsInterfaceDecl(_) => {}
            },
            _ => {}
        }
    }
    module
}

fn reduce_decl(decl: &mut Decl) {
    match decl {
        Decl::Fn(f) => reduce_function(&mut f.function),
        Decl::Class(c) => reduce_class(&mut c.class.body),
        Decl::Var(var) => {
            for declarator in &mut var.decls {
                if matches!(&declarator.name, Pat::Ident(binding) if binding.type_ann.is_some()) {
                    declarator.init = None;
                }
            }
        }
        _ => {}
    }
}

/// Empties a function's body when its return type is written.
fn reduce_function(function: &mut Function) {
    if function.return_type.is_some()
        && let Some(body) = &mut function.body
    {
        body.stmts.clear();
    }
}

fn reduce_class(members: &mut [ClassMember]) {
    for member in members {
        match member {
            ClassMember::Method(method) => reduce_function(&mut method.function),
            ClassMember::PrivateMethod(method) => reduce_function(&mut method.function),
            ClassMember::Constructor(constructor) => {
                if let Some(body) = &mut constructor.body {
                    body.stmts.clear();
                }
            }
            _ => {}
        }
    }
}

/// The module printed back, minified and without comments.
fn print(module: &Module) -> Vec<u8> {
    let cm = Lrc::new(SourceMap::default());
    let mut buf = Vec::new();
    let mut emitter = Emitter {
        cfg: Config::default().with_minify(true),
        cm: cm.clone(),
        comments: None,
        wr: JsWriter::new(cm, "\n", &mut buf, None),
    };
    // Printing into a `Vec` does not fail.
    let _ = emitter.emit_module(module);
    buf
}
