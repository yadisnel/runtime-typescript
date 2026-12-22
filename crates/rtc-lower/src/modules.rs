//! Modules (009 FR-015): one function per module that runs its top level, in post-order of the imports, and the flags
//! of the bindings that something may read before their declaration runs.

use std::collections::{HashMap, HashSet};

use rtc_ir::Type;
use rtc_swc::ast::{Decl, Expr, FnDecl, Function, Ident, Module, ModuleDecl, ModuleItem, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::source_map::LineIndex;
use rtc_types::File;
use rtc_types::ir::{ModuleIr, Program, SymbolId, SymbolKind};
use rtc_types::walk::{Visit, walk_expr, walk_item, walk_module};

use crate::captures::{Captures, names};
use crate::context::{FunctionCx, Lower, ModuleCx, Shared};
use crate::functions::Source;
use crate::objects::Objects;
use crate::{Lowered, Options, functions};

type Symbols = HashMap<(usize, Span), SymbolId>;

/// Lowers every module of `program`.
pub(crate) fn lower(program: &Program, files: &[File<'_>], options: Options, symbols: &Symbols) -> Lowered {
    let modules: Vec<&ModuleIr> = program.modules.iter().filter(|m| !m.name.ends_with(".d.ts")).collect();
    let declared = modules.iter().flat_map(|m| declared_functions(&m.ast).map(|f| (m.file, f.ident.span)));
    let functions = declared.filter_map(|key| symbols.get(&key).copied()).collect();
    let late = modules.iter().flat_map(|m| late_bindings(program, m, symbols)).collect();
    let objects = Objects::new(program, symbols);
    let shared = Shared { program, options, objects, symbols, functions, late };
    let mut out = Lowered::default();
    for module in modules {
        let mut cx = ModuleCx {
            shared: &shared,
            file: module.file,
            index: LineIndex::new(files[module.file].text),
            captures: Captures::new(program, module.file, &module.ast, symbols),
            out: rtc_ir::Module {
                name: module.name.clone(),
                files: vec![module.name.clone()],
                ..rtc_ir::Module::default()
            },
            unsupported: Vec::new(),
            names: HashMap::new(),
        };
        cx.module(&module.ast);
        out.program.initializers.push(initializer(&module.name));
        out.program.modules.push(cx.out);
        out.unsupported.extend(cx.unsupported);
    }
    out
}

/// The name of the function that runs the top level of a module.
fn initializer(module: &str) -> String {
    format!("{module}#@init")
}

/// The statement of an item, exported or not.
fn declaration(item: &ModuleItem) -> Option<&Decl> {
    match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(&export.decl),
        _ => None,
    }
}

/// The functions a module declares at its top level, with a body.
fn declared_functions(module: &Module) -> impl Iterator<Item = &FnDecl> {
    let decls = module.body.iter().filter_map(declaration);
    decls.filter_map(|d| if let Decl::Fn(f) = d { Some(f) } else { None }).filter(|f| f.function.body.is_some())
}

impl ModuleCx<'_> {
    fn module(&mut self, module: &Module) {
        for function in declared_functions(module) {
            if let Err(error) = self.declared_function(function) {
                self.unsupported.push(error);
            }
        }
        if let Err(error) = self.top_level(module) {
            self.unsupported.push(error);
        }
    }

    fn declared_function(&mut self, function: &FnDecl) -> Lower<()> {
        let symbol = self.declared(&function.ident)?;
        let Some(source) = Source::function(&function.function) else { return Ok(()) };
        self.runs_through(&source)?;
        let ty = self.program().symbols[symbol].ty;
        let name = self.unique_name(self.global_name(symbol));
        functions::lower(self, name, &source, ty, None)
    }

    /// The function that runs the top level of the module.
    fn top_level(&mut self, module: &Module) -> Lower<()> {
        let position = self.out.functions.len();
        let name = initializer(&self.out.name);
        let mut function = FunctionCx::new(self, name, Type::Void, module.span);
        for item in &module.body {
            function.item(item)?;
        }
        function.body.end(rtc_ir::Op::Return(None));
        let done = function.finish(module.span)?;
        self.out.functions.insert(position, done);
        Ok(())
    }
}

impl FunctionCx<'_, '_> {
    fn item(&mut self, item: &ModuleItem) -> Lower<()> {
        match item {
            ModuleItem::Stmt(stmt) => self.stmt(stmt),
            ModuleItem::ModuleDecl(decl) => match decl {
                ModuleDecl::ExportDecl(export) => {
                    // The names and the span of the declaration itself.
                    let stmt = Stmt::Decl(export.decl.clone());
                    self.stmt(&stmt)
                }
                ModuleDecl::Import(_) | ModuleDecl::ExportNamed(_) | ModuleDecl::ExportAll(_) => Ok(()),
                other => self.fail(other.span(), "this kind of export"),
            },
        }
    }
}

/// The bindings of a module that something may read before their declaration runs: one that a function or another module
/// reads, when the module is in an import cycle or runs a call before the declaration.
fn late_bindings(program: &Program, module: &ModuleIr, symbols: &Symbols) -> HashSet<SymbolId> {
    let mut reads = Reads { program, file: module.file, depth: 0, found: HashSet::new() };
    walk_module(&mut reads, &module.ast);
    let cyclic = reaches(program, module.file, module.file);
    if cyclic {
        for other in program.modules.iter().filter(|m| m.file != module.file) {
            // Another module of the cycle can run first, so its top level counts as a function does.
            let mut outside = Reads { program, file: other.file, depth: 1, found: HashSet::new() };
            walk_module(&mut outside, &other.ast);
            reads.found.extend(outside.found);
        }
    }
    let mut out = HashSet::new();
    let mut runs_code = cyclic;
    for item in &module.ast.body {
        let mut calls = Calls(false);
        walk_item(&mut calls, item);
        runs_code |= calls.0;
        if let Some(Decl::Var(vars)) = declaration(item)
            && runs_code
        {
            let idents = vars.decls.iter().flat_map(|d| names(&d.name));
            out.extend(idents.filter_map(|ident| symbols.get(&(module.file, ident.span)).copied()));
        }
    }
    out.retain(|symbol| reads.found.contains(symbol));
    out
}

/// Whether the imports of `from` lead to `to`.
fn reaches(program: &Program, from: usize, to: usize) -> bool {
    let mut seen = HashSet::new();
    let mut pending = vec![from];
    while let Some(file) = pending.pop() {
        for &next in program.module(file).map_or(&[][..], |m| &m.imports) {
            if next == to {
                return true;
            }
            if seen.insert(next) {
                pending.push(next);
            }
        }
    }
    false
}

/// The module bindings that the functions of a module read.
struct Reads<'p> {
    program: &'p Program,
    file: usize,
    /// How many functions the walk is in.
    depth: usize,
    found: HashSet<SymbolId>,
}

impl Reads<'_> {
    fn read(&mut self, ident: &Ident) {
        let mut symbol = self.program.symbol_of(self.file, ident);
        while let Some(target) = symbol.and_then(|s| self.program.symbols[s].target) {
            symbol = Some(target);
        }
        let binding = symbol.filter(|s| self.program.symbols[*s].kind == SymbolKind::ModuleBinding);
        self.found.extend(binding.filter(|_| self.depth > 0));
    }
}

impl<'a> Visit<'a> for Reads<'_> {
    fn function(&mut self, function: &'a Function) {
        self.depth += 1;
        rtc_types::walk::walk_function(self, function);
        self.depth -= 1;
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Ident(ident) = expr {
            self.read(ident);
        }
        let inside = usize::from(matches!(expr, Expr::Arrow(_)));
        self.depth += inside;
        walk_expr(self, expr);
        self.depth -= inside;
    }
}

/// Whether the walk met something that runs a function: a call, a `new` or a tagged template. What is inside a function
/// does not run where it is written.
struct Calls(bool);

impl<'a> Visit<'a> for Calls {
    fn function(&mut self, _: &'a Function) {}

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(_) => {}
            Expr::Call(_) | Expr::New(_) | Expr::TaggedTpl(_) => self.0 = true,
            _ => walk_expr(self, expr),
        }
    }
}
