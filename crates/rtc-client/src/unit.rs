//! A module of the program, or of `std/ui/client/`, as statements whose names have numbers, with what it imports and what
//! it exports.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{
    AssignOp, AssignTarget, Callee, Class, ClassDecl, ClassMember, Decl, DefaultDecl, EmptyStmt, ExportSpecifier, Expr,
    ExprOrSpread, FnDecl, Ident, ImportSpecifier, MemberProp, Module, ModuleDecl, ModuleExportName, ModuleItem,
    ObjectPatProp, Pat, Prop, PropOrSpread, SimpleAssignTarget, Stmt, UnaryOp, VarDecl,
};
use rtc_swc::common::{DUMMY_SP, Span, Spanned, SyntaxContext};
use rtc_syntax::walk_mut::{Change, change_module};
use rtc_types::intern::Interner;
use rtc_types::ir::{Program, SymbolId};

use crate::emit::{self, Problem};
use crate::names::{self, Numbering, binding};
use crate::stubs::Stubs;
use crate::{Settings, props, tree, web_globals};
pub(crate) mod loads;
mod server;

/// The folder of the runtime of the browser in `std/`.
pub(crate) const RUNTIME: &str = "ui/client/";
/// What the code of the emitter calls.
pub(crate) const EMITTED: &str = "ui/client/emitted.ts";
/// What the program gets from `rt:ui`.
pub(crate) const UI: &str = "ui/client/mod.ts";
/// What it gets from `rt:i18n`.
const I18N: &str = "ui/client/i18n.ts";
/// The calls of the server functions.
pub(crate) const SERVER_FUNCTIONS: &str = "ui/client/fn.ts";
/// The conversions and the operations of `rt:num`.
const NUM: &str = "ui/client/num.ts";
/// The modules of `std/` that the browser has in another way, by how their names start.
const IN_BROWSER: [(&str, &str); 11] = [
    ("rt:ui", UI),
    ("rt:i18n", I18N),
    ("rt:auth/passkey.ts", "ui/client/passkey.ts"),
    ("rt:num/ops.ts", NUM),
    ("rt:num/convert.ts", NUM),
    ("rt:num/bigint.ts", "num/bigint.ts"),
    ("rt:num/decimal.ts", "num/decimal.ts"),
    ("rt:num/errors.ts", "num/errors.ts"),
    ("rt:num/parse.ts", "num/parse.ts"),
    ("rt:num/single.ts", "num/single.ts"),
    ("rt:result/mod.ts", RESULT),
];
/// The module of `rt:result`, which the browser has as the server does.
const RESULT: &str = "result/mod.ts";
/// What takes the place, for the modules of `std/` that the runtime takes as they are, of the ones that they import and
/// only the server has.
const REPLACED: [(&str, &str); 3] = [
    ("num/native.ts", "ui/client/num_native.ts"),
    ("lang/intl.ts", "ui/client/num_native.ts"),
    ("result/native.ts", "ui/client/result.ts"),
];
/// The name, in what the emitter makes, of a variable whose number is known.
const OTHER: &str = "@other";
const DEFAULT: &str = "default";
/// The name of a default export that has none.
const UNNAMED: &str = "@default";

/// Which module a unit is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// The module of a file of the program.
    Program(usize),
    /// A file of `std/`, by its path there.
    Runtime(String),
}

/// What an imported name, or an exported one, is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// A variable of the unit itself.
    Own(u32),
    /// What another module exports with this name.
    Export(Key, String),
    /// What a file of the program declares at a place.
    Declared(usize, Span),
    /// The object of all that a module exports.
    Whole(Key),
    /// What the browser has with this name.
    Global(String),
}

/// A statement of the top level.
#[derive(Debug)]
pub(crate) struct Item {
    pub stmt: Stmt,
    /// Its place in the file.
    pub place: Span,
    /// The numbers of the variables that it declares.
    pub declares: Vec<u32>,
    /// The numbers of those that it names, in the order in which it names them.
    pub uses: Vec<u32>,
    /// Whether it does something when nothing uses what it declares.
    pub has_effect: bool,
    /// The files that it loads with `import()`, each with the place of the text that names it.
    pub loads: Vec<(usize, Span)>,
    /// The function of the module that it only gives a member to, as in `i32.MAX = 1`: who needs one needs the other.
    pub member_of: Option<u32>,
    /// Whether the browser needs it.
    pub is_live: bool,
}

impl Item {
    pub fn new(mut stmt: Stmt) -> Self {
        let place = place_of(&stmt);
        let mut declares = Vec::new();
        if let Stmt::Decl(decl) = &stmt {
            names::of_decl(decl, &mut declares);
        }
        let declares: Vec<u32> = declares.iter().map(binding).collect();
        let mut uses = Vec::new();
        let mut known: HashSet<u32> = declares.iter().copied().chain([0]).collect();
        names::each_of(&mut stmt, &mut |name| {
            if known.insert(binding(name)) {
                uses.push(binding(name));
            }
        });
        let has_effect = !is_pure_statement(&stmt);
        let loads = loads::of(&stmt);
        Self { stmt, place, declares, uses, loads, has_effect, member_of: None, is_live: false }
    }
}

/// A module.
#[derive(Debug)]
pub(crate) struct Unit {
    pub key: Key,
    pub items: Vec<Item>,
    /// What each imported variable is.
    pub imports: HashMap<u32, Source>,
    pub exports: HashMap<String, Source>,
    /// The place of each imported name.
    pub import_places: HashMap<u32, Span>,
    /// The modules whose exports are also of this one.
    pub stars: Vec<Key>,
    /// The modules imported for what they do.
    pub bare: Vec<Key>,
    /// The modules of the server imported for what they do, each with the place of its name.
    pub refused: Vec<(usize, Span)>,
    /// The variable declared at each place.
    pub places: HashMap<Span, u32>,
    pub is_live: bool,
}

/// What the units are made from.
pub(crate) struct Loader<'p> {
    pub program: &'p Program,
    stubs: &'p dyn Stubs,
    messages: &'p HashMap<(usize, Span), String>,
    /// The types of the program, and those that the emitter makes of them.
    types: Interner,
    /// The symbol declared at each place of the program.
    symbols: HashMap<(usize, Span), SymbolId>,
    pub is_release: bool,
    is_hot: bool,
    pub numbering: Numbering,
    pub problems: Vec<Problem>,
    /// The variables that some module imports.
    imported: HashSet<u32>,
}

/// What a module says of its imports and exports, by the names of its variables.
#[derive(Default)]
struct Outside {
    imports: Vec<(Ident, Source)>,
    exports: Vec<(String, String)>,
    others: Vec<(String, Source)>,
    stars: Vec<Key>,
    bare: Vec<Key>,
}

impl<'p> Loader<'p> {
    pub fn new(program: &'p Program, settings: &Settings<'p>) -> Self {
        let symbols = program.symbols.iter().enumerate();
        let symbols = symbols.map(|(id, symbol)| ((symbol.file, symbol.decl), id)).collect();
        let types = program.types.clone();
        Self {
            program,
            stubs: settings.stubs,
            messages: settings.messages,
            types,
            symbols,
            is_release: settings.is_release,
            is_hot: settings.is_hot,
            numbering: Numbering::default(),
            problems: Vec::new(),
            imported: HashSet::new(),
        }
    }

    pub fn is_import(&self, number: u32) -> bool {
        self.imported.contains(&number)
    }

    /// The unit of a file of the program.
    pub fn of_program(&mut self, file: usize) -> Unit {
        if self.is_of_server(file) {
            return self.of_server(file);
        }
        let (ast, mut problems) =
            emit::module((self.program, &mut self.types), file, self.messages, (self.is_release, self.is_hot));
        self.problems.append(&mut problems);
        let mut outside = Outside::default();
        let ast = loads::marked(self.program, file, ast);
        let ast = split(ast, &mut outside, &|_| Imported::Symbols(file));
        let mut unit = self.unit(Key::Program(file), ast, outside);
        let Some(module) = self.program.module(file) else { return unit };
        for (name, symbol) in &module.export_symbols {
            // The value of `export default` has no place of its own.
            let source = self.source_of(*symbol);
            if matches!(source, Source::Global(_)) {
                unit.exports.insert(name.clone(), source);
            } else {
                unit.exports.entry(name.clone()).or_insert(source);
            }
        }
        for (place, of) in &module.run_imports {
            if self.is_of_server(*of) {
                unit.refused.push((*of, *place));
            } else {
                unit.bare.push(self.key_of(*of));
            }
        }
        unit
    }

    /// The unit of the file `path` of `std/`, whose tree is `ast`.
    pub fn of_runtime(&mut self, path: &str, ast: Module) -> Unit {
        let mut outside = Outside::default();
        let ast = split(emit::plain(ast, self.is_release), &mut outside, &|import| Imported::At(beside(path, import)));
        self.unit(Key::Runtime(path.to_owned()), ast, outside)
    }

    pub fn key_of(&self, file: usize) -> Key {
        key_of(self.program, file)
    }

    /// Where the value of a symbol of the program comes from.
    fn source_of(&self, symbol: SymbolId) -> Source {
        source_of(self.program, symbol)
    }

    fn unit(&mut self, key: Key, mut ast: Module, outside: Outside) -> Unit {
        let top = names::resolve(&mut ast, &mut self.numbering);
        // The last statement only declares the imports.
        ast.body.pop();
        let number = |name: &str| top.get(name).map(|ctxt| ctxt.binding());
        let mut imports = HashMap::new();
        let mut import_places = HashMap::new();
        let mut stubs = Vec::new();
        for (local, source) in outside.imports {
            if let (Key::Program(file), Some(number)) = (&key, number(&local.sym))
                && let Some(symbol) = self.server_symbol(*file, &local)
            {
                stubs.push((*file, local, number, symbol));
                continue;
            }
            let source = match (&source, &key) {
                (Source::Declared(..), Key::Program(file)) => {
                    let symbol = self.symbols.get(&(*file, local.span));
                    symbol.map(|symbol| self.source_of(*symbol))
                }
                _ => Some(source),
            };
            if let (Some(source), Some(number)) = (source, number(&local.sym)) {
                imports.insert(number, source);
                import_places.insert(number, local.span);
            }
        }
        let own = outside.exports.into_iter();
        let own = own.filter_map(|(name, local)| {
            let number = number(&local)?;
            Some((name, imports.get(&number).cloned().unwrap_or(Source::Own(number))))
        });
        let mut exports: HashMap<String, Source> = own.collect();
        exports.extend(outside.others);
        let places = places_of(&ast);
        let mut outer = Outer::new(self.program, &mut self.numbering, &mut imports);
        change_module(&mut ast, &mut outer);
        outer.calls(&mut ast);
        let Outer { places: read, of_server, .. } = outer;
        import_places.extend(read);
        if let Key::Program(file) = key {
            stubs.extend(of_server.into_iter().map(|(local, number, symbol)| (file, local, number, symbol)));
        }
        let mut items: Vec<Item> = Vec::new();
        for (file, local, number, symbol) in stubs {
            items.extend(self.stub(file, &local, number, symbol, &mut imports));
        }
        items.extend(ast.body.into_iter().filter_map(stmt_of).map(Item::new));
        note_members(&mut items);
        self.imported.extend(imports.keys());
        let (stars, bare) = (outside.stars, outside.bare);
        Unit { items, imports, exports, import_places, stars, bare, places, ..Unit::empty(key) }
    }

    /// The function that makes the props of type `props` of what the page has; none when they are that already.
    pub fn reader(&mut self, props: rtc_types::intern::TypeId) -> Option<Expr> {
        props::reader(self.program, &mut self.types, props)
    }

    /// The variable `(value) => component(reader(value))`, for the module `unit`.
    pub fn with_reader(&mut self, name: &str, component: u32, reader: Expr, unit: &mut Unit) -> (u32, Item) {
        const VALUE: &str = "@props";
        let read = tree::call(reader, vec![tree::name(VALUE)]);
        let whole = tree::giving(&[VALUE], tree::call(tree::name(OTHER), vec![read]));
        let ctxt = self.numbering.next();
        let component = SyntaxContext::of_binding(component);
        let item = self.item((&format!("{name}Island"), ctxt), whole, (name, component), &mut unit.imports);
        self.imported.extend(unit.imports.keys());
        (ctxt.binding(), item)
    }

    /// The constant `name` with the value `expr`, where [`OTHER`] is the variable `other`.
    fn item(
        &mut self,
        (name, ctxt): (&str, SyntaxContext),
        expr: Expr,
        (other, of_other): (&str, SyntaxContext),
        imports: &mut HashMap<u32, Source>,
    ) -> Item {
        let mut ast = Module { body: vec![ModuleItem::Stmt(tree::constant(name, expr))], ..Module::default() };
        let own = names::resolve(&mut ast, &mut self.numbering).get(name).copied().unwrap_or_default();
        names::each(&mut ast, &mut |ident| {
            if &*ident.sym == OTHER {
                (ident.sym, ident.ctxt) = (other.into(), of_other);
            } else if ident.ctxt == own {
                ident.ctxt = ctxt;
            }
        });
        Outer::new(self.program, &mut self.numbering, imports).calls(&mut ast);
        let stmt = ast.body.pop().and_then(stmt_of).unwrap_or(Stmt::Empty(EmptyStmt { span: DUMMY_SP }));
        Item::new(stmt)
    }

    /// Reports what `unit` takes of the library by `name` at `span`, which has code only for the server.
    pub fn only_on_server(&mut self, unit: &Unit, name: &str, span: Span) {
        let Key::Program(file) = &unit.key else { return };
        let message = format!("An island cannot use `{name}`, which has no code for the browser.");
        self.problems.push(Problem { file: *file, span, code: emit::NOT_IN_BROWSER, message });
    }

    /// Reports the import `number` of `unit` when the browser has nothing for it.
    pub fn not_there(&mut self, unit: &Unit, number: u32, source: &Source) {
        let span = unit.import_places.get(&number).copied().unwrap_or(DUMMY_SP);
        if let Source::Export(Key::Runtime(_), name) = source {
            self.only_on_server(unit, name, span);
            return;
        }
        let (Key::Program(file), Source::Declared(of, _)) = (&unit.key, source) else { return };
        let name = self.program.module(*of).map_or("", |module| module.name.as_str());
        let message = format!("An island cannot use this value of {name}, which has no code for the browser.");
        self.problems.push(Problem { file: *file, span, code: emit::NOT_IN_BROWSER, message });
    }
}

impl Unit {
    /// One that has nothing yet.
    fn empty(key: Key) -> Self {
        Self {
            key,
            items: Vec::new(),
            imports: HashMap::new(),
            exports: HashMap::new(),
            import_places: HashMap::new(),
            stars: Vec::new(),
            bare: Vec::new(),
            refused: Vec::new(),
            places: HashMap::new(),
            is_live: false,
        }
    }
}

/// Where the value of a symbol of `program` comes from.
fn source_of(program: &Program, symbol: SymbolId) -> Source {
    let of = &program.symbols[program.target_of(symbol)];
    if let Some(module) = of.namespace {
        return Source::Whole(key_of(program, module));
    }
    let module = program.module(of.file).map_or("", |module| module.name.as_str());
    if web_globals::is_global(module, &of.name) {
        return Source::Global(of.name.clone());
    }
    match key_of(program, of.file) {
        Key::Program(file) => Source::Declared(file, of.decl),
        key @ Key::Runtime(_) => Source::Export(key, of.name.clone()),
    }
}

/// The module of the browser of `file`: one of the runtime for those of [`IN_BROWSER`].
fn key_of(program: &Program, file: usize) -> Key {
    let name = program.module(file).map_or("", |module| module.name.as_str());
    let own = IN_BROWSER.iter().find(|(start, _)| name.starts_with(start));
    own.map_or(Key::Program(file), |(_, path)| Key::Runtime((*path).to_owned()))
}

/// Where the names of an import come from.
enum Imported {
    /// The symbols of a file of the program say it.
    Symbols(usize),
    /// A file of `std/`.
    At(Option<String>),
}

/// The file of `std/` that `import` names in the file `path`.
fn beside(path: &str, import: &str) -> Option<String> {
    let mut folders: Vec<&str> = path.split('/').collect();
    folders.pop();
    for part in import.split('/') {
        match part {
            "." => {}
            ".." => {
                folders.pop()?;
            }
            part => folders.push(part),
        }
    }
    if import == "rt:result" {
        return Some(RESULT.to_owned());
    }
    let path = import.starts_with('.').then(|| folders.join("/"))?;
    let replaced = REPLACED.iter().find(|(replaced, _)| *replaced == path);
    Some(replaced.map_or(path, |(_, other)| (*other).to_owned()))
}

/// The statements of `ast` without its imports and exports, which go to `outside`.
fn split(ast: Module, outside: &mut Outside, find: &dyn Fn(&str) -> Imported) -> Module {
    let mut body = Vec::new();
    let mut imported = Vec::new();
    for item in ast.body {
        let decl = match item {
            ModuleItem::Stmt(stmt) => {
                body.extend(apart(stmt));
                continue;
            }
            ModuleItem::ModuleDecl(decl) => decl,
        };
        match decl {
            ModuleDecl::Import(import) if !import.type_only => {
                imported.extend(import_of(&import, outside, find));
            }
            ModuleDecl::ExportDecl(export) if !emit::declares_only_type(&export.decl) => {
                let mut declared = Vec::new();
                names::of_decl(&export.decl, &mut declared);
                outside.exports.extend(declared.iter().map(|name| (name.sym.to_string(), name.sym.to_string())));
                body.extend(apart(Stmt::Decl(export.decl)));
            }
            ModuleDecl::ExportNamed(export) if !export.type_only => {
                let from = export.src.as_ref().map(|src| find(&src.value.to_string_lossy()));
                export.specifiers.iter().for_each(|specifier| export_of(specifier, from.as_ref(), outside));
            }
            ModuleDecl::ExportAll(export) if !export.type_only => {
                if let Imported::At(Some(path)) = find(&export.src.value.to_string_lossy()) {
                    outside.stars.push(Key::Runtime(path));
                }
            }
            ModuleDecl::ExportDefaultExpr(export) => {
                outside.exports.push((DEFAULT.to_owned(), UNNAMED.to_owned()));
                body.push(placed(tree::constant(UNNAMED, *export.expr), export.span));
            }
            ModuleDecl::ExportDefaultDecl(export) => body.extend(default_of(export.decl, outside)),
            _ => {}
        }
    }
    // The names stay declared, so that they get their numbers.
    let imports = tree::declared(imported.into_iter().map(|name| (name, tree::truth(true))).collect());
    let body = body.into_iter().chain([imports]).map(ModuleItem::Stmt).collect();
    Module { body, ..Module::default() }
}

/// `stmt`, a constant, at `place`.
fn placed(mut stmt: Stmt, place: Span) -> Stmt {
    if let Stmt::Decl(Decl::Var(var)) = &mut stmt {
        var.decls.iter_mut().for_each(|declarator| declarator.span = place);
    }
    stmt
}

/// The place of a statement: that of its variable when it declares only one.
fn place_of(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::Decl(Decl::Var(var)) => var.decls.first().map_or(var.span, |declarator| declarator.span),
        _ => stmt.span(),
    }
}

/// A statement for each variable.
fn apart(stmt: Stmt) -> Vec<Stmt> {
    let Stmt::Decl(Decl::Var(var)) = stmt else { return vec![stmt] };
    let VarDecl { span, ctxt, kind, declare, decls } = *var;
    let one = |declarator| VarDecl { span, ctxt, kind, declare, decls: vec![declarator] };
    decls.into_iter().map(|declarator| Stmt::Decl(Decl::Var(Box::new(one(declarator))))).collect()
}

fn exported(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(text) => text.value.to_string_lossy().into_owned(),
    }
}

fn import_of(import: &rtc_swc::ast::ImportDecl, outside: &mut Outside, find: &dyn Fn(&str) -> Imported) -> Vec<Ident> {
    let from = find(&import.src.value.to_string_lossy());
    if import.specifiers.is_empty()
        && let Imported::At(Some(path)) = &from
    {
        outside.bare.push(Key::Runtime(path.clone()));
    }
    let mut locals = Vec::new();
    for specifier in &import.specifiers {
        let (local, name) = match specifier {
            ImportSpecifier::Named(named) if named.is_type_only => continue,
            ImportSpecifier::Named(named) => {
                let name = named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), exported);
                (&named.local, Some(name))
            }
            ImportSpecifier::Default(default) => (&default.local, Some(DEFAULT.to_owned())),
            ImportSpecifier::Namespace(namespace) => (&namespace.local, None),
        };
        let source = match (&from, name) {
            // The symbol of the name says more than this.
            (Imported::Symbols(file), _) => Source::Declared(*file, local.span),
            (Imported::At(None), _) => continue,
            (Imported::At(Some(path)), Some(name)) => Source::Export(Key::Runtime(path.clone()), name),
            (Imported::At(Some(path)), None) => Source::Whole(Key::Runtime(path.clone())),
        };
        outside.imports.push((local.clone(), source));
        locals.push(local.clone());
    }
    locals
}

fn export_of(specifier: &ExportSpecifier, from: Option<&Imported>, outside: &mut Outside) {
    let (name, to) = match specifier {
        ExportSpecifier::Named(named) if named.is_type_only => return,
        ExportSpecifier::Named(named) => {
            let name = exported(&named.orig);
            let to = named.exported.as_ref().map_or_else(|| name.clone(), exported);
            (Some(name), to)
        }
        ExportSpecifier::Namespace(namespace) => (None, exported(&namespace.name)),
        ExportSpecifier::Default(_) => return,
    };
    match (from, name) {
        (None, Some(name)) => outside.exports.push((to, name)),
        (Some(Imported::At(Some(path))), name) => {
            let key = Key::Runtime(path.clone());
            let source = match name {
                Some(name) => Source::Export(key, name),
                None => Source::Whole(key),
            };
            outside.others.push((to, source));
        }
        // The symbols of the program say what it is.
        _ => {}
    }
}

fn default_of(decl: DefaultDecl, outside: &mut Outside) -> Option<Stmt> {
    let unnamed = || tree::ident(UNNAMED);
    let (name, decl) = match decl {
        DefaultDecl::Fn(function) if function.function.body.is_none() => return None,
        DefaultDecl::Fn(function) => {
            let ident = function.ident.unwrap_or_else(unnamed);
            (ident.sym.to_string(), Decl::Fn(FnDecl { ident, declare: false, function: function.function }))
        }
        DefaultDecl::Class(class) => {
            let ident = class.ident.unwrap_or_else(unnamed);
            (ident.sym.to_string(), Decl::Class(ClassDecl { ident, declare: false, class: class.class }))
        }
        DefaultDecl::TsInterfaceDecl(_) => return None,
    };
    outside.exports.push((DEFAULT.to_owned(), name));
    Some(Stmt::Decl(decl))
}

/// Makes each name from outside the module one of its imports: `space.name`, where `space` is `import * as space`, and
/// what the emitter calls.
struct Outer<'u> {
    program: &'u Program,
    numbering: &'u mut Numbering,
    imports: &'u mut HashMap<u32, Source>,
    made: HashMap<(Option<u32>, String), SyntaxContext>,
    /// Where the program first reads each member of a namespace.
    places: HashMap<u32, Span>,
    /// The members of the modules of the server, each with its number and its symbol.
    of_server: Vec<(Ident, u32, SymbolId)>,
}

impl<'u> Outer<'u> {
    fn new(program: &'u Program, numbering: &'u mut Numbering, imports: &'u mut HashMap<u32, Source>) -> Self {
        Self { program, numbering, imports, made: HashMap::new(), places: HashMap::new(), of_server: Vec::new() }
    }

    /// The symbol that the file `key` of the program exports as `name`.
    fn exported(&self, key: &Key, name: &str) -> Option<SymbolId> {
        let Key::Program(file) = key else { return None };
        let exports = &self.program.module(*file)?.export_symbols;
        exports.iter().find(|(export, _)| export == name).map(|(_, symbol)| self.program.target_of(*symbol))
    }

    fn number(&mut self, of: Option<u32>, name: &str, source: Source) -> SyntaxContext {
        let (numbering, imports) = (&mut *self.numbering, &mut *self.imports);
        *self.made.entry((of, name.to_owned())).or_insert_with(|| {
            let ctxt = numbering.next();
            imports.insert(ctxt.binding(), source);
            ctxt
        })
    }

    /// The functions of the runtime that the emitter calls.
    fn calls(&mut self, ast: &mut Module) {
        names::each(ast, &mut |name| {
            if binding(name) == 0
                && let Some(function) = name.sym.strip_prefix('@').map(str::to_owned)
            {
                let source = Source::Export(Key::Runtime(EMITTED.to_owned()), function.clone());
                name.ctxt = self.number(None, &function, source);
                self.places.entry(name.ctxt.binding()).or_insert(name.span);
                name.sym = function.as_str().into();
            }
        });
    }
}

impl Change for Outer<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        let Expr::Member(member) = &*expr else { return };
        let (Expr::Ident(space), MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop) else { return };
        let space = binding(space);
        let Some(Source::Whole(key)) = self.imports.get(&space).cloned() else { return };
        let symbol = self.exported(&key, &name.sym);
        let file = symbol.map(|symbol| self.program.symbols[symbol].file);
        let is_of_server = file.is_some_and(|file| server::is_of_server(self.program, file));
        let source = match symbol {
            // Its members are read one by one too.
            Some(symbol) if self.program.symbols[symbol].namespace.is_some() => source_of(self.program, symbol),
            _ => Source::Export(key, name.sym.to_string()),
        };
        let is_new = !self.made.contains_key(&(Some(space), name.sym.to_string()));
        let is_function = is_of_server && !matches!(source, Source::Whole(_));
        let ctxt = self.number(Some(space), &name.sym, source);
        self.places.entry(ctxt.binding()).or_insert(member.span);
        if let Some(symbol) = symbol.filter(|_| is_new && is_function) {
            let local = Ident { span: member.span, ..tree::ident(&name.sym) };
            self.imports.remove(&ctxt.binding());
            self.of_server.push((local, ctxt.binding(), symbol));
        }
        *expr = Expr::Ident(Ident { ctxt, ..tree::ident(&name.sym) });
    }
}

/// Finds the statements that only give a member to a function of the module.
fn note_members(items: &mut [Item]) {
    let functions = items.iter().filter(|item| matches!(item.stmt, Stmt::Decl(Decl::Fn(_))));
    let functions: HashSet<u32> = functions.flat_map(|item| item.declares.clone()).collect();
    for item in items {
        item.member_of = member_given(&item.stmt).filter(|function| functions.contains(function));
        item.has_effect &= item.member_of.is_none();
    }
}

/// The variable to which `stmt` gives a member whose value does nothing else.
fn member_given(stmt: &Stmt) -> Option<u32> {
    let Stmt::Expr(of) = stmt else { return None };
    let Expr::Assign(assign) = of.expr.as_ref() else { return None };
    let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left else { return None };
    let (Expr::Ident(name), MemberProp::Ident(_)) = (member.obj.as_ref(), &member.prop) else { return None };
    (assign.op == AssignOp::Assign && is_pure(&assign.right)).then(|| binding(name))
}

/// Whether a statement of the top level only declares something.
fn is_pure_statement(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty(_) | Stmt::Decl(Decl::Fn(_)) => true,
        Stmt::Decl(Decl::Class(class)) => is_pure_class(&class.class),
        Stmt::Decl(Decl::Var(var)) => {
            var.decls.iter().all(|one| is_pure_pat(&one.name) && one.init.as_ref().is_none_or(|init| is_pure(init)))
        }
        _ => false,
    }
}

fn is_pure_pat(pat: &Pat) -> bool {
    match pat {
        Pat::Ident(_) => true,
        Pat::Object(object) => object.props.iter().all(|prop| match prop {
            ObjectPatProp::KeyValue(kv) => is_pure_pat(&kv.value),
            ObjectPatProp::Assign(assign) => assign.value.as_ref().is_none_or(|value| is_pure(value)),
            ObjectPatProp::Rest(rest) => is_pure_pat(&rest.arg),
        }),
        _ => false,
    }
}

fn is_pure_class(class: &Class) -> bool {
    class.super_class.as_ref().is_none_or(|base| is_pure(base))
        && class.body.iter().all(|member| match member {
            ClassMember::ClassProp(prop) if prop.is_static => prop.value.as_ref().is_none_or(|value| is_pure(value)),
            ClassMember::PrivateProp(prop) if prop.is_static => prop.value.as_ref().is_none_or(|value| is_pure(value)),
            ClassMember::StaticBlock(_) => false,
            _ => true,
        })
}

/// The classes of the browser that do nothing else when they make an object of values.
const PURE_CLASSES: [&str; 5] = ["Map", "Set", "WeakMap", "WeakSet", "AbortController"];
/// The functions that only make an object: those of the emitter, and those of the library.
const PURE_CALLS: [&str; 11] = [
    "element",
    "@element",
    "@kept",
    "@keptState",
    "Symbol",
    "signal",
    "store",
    "createContext",
    "defineMessages",
    // The browser has none, and only an island that needs its value is wrong.
    "comptime",
    "@comptime",
];

/// Whether `expr` does nothing but give its value.
pub(crate) fn is_pure(expr: &Expr) -> bool {
    let all = |args: &[ExprOrSpread]| args.iter().all(|arg| arg.spread.is_none() && is_pure(&arg.expr));
    match expr {
        Expr::Ident(_) | Expr::Lit(_) | Expr::Arrow(_) | Expr::Fn(_) | Expr::This(_) => true,
        Expr::Paren(e) => is_pure(&e.expr),
        Expr::Class(class) => is_pure_class(&class.class),
        Expr::Member(member) => {
            is_pure(&member.obj) && !matches!(&member.prop, MemberProp::Computed(key) if !is_pure(&key.expr))
        }
        Expr::Unary(unary) => unary.op != UnaryOp::Delete && is_pure(&unary.arg),
        Expr::Bin(binary) => is_pure(&binary.left) && is_pure(&binary.right),
        Expr::Cond(cond) => is_pure(&cond.test) && is_pure(&cond.cons) && is_pure(&cond.alt),
        Expr::Tpl(template) => template.exprs.iter().all(|expr| is_pure(expr)),
        Expr::Array(array) => array.elems.iter().flatten().all(|one| one.spread.is_none() && is_pure(&one.expr)),
        Expr::Object(object) => object.props.iter().all(|prop| match prop {
            PropOrSpread::Spread(spread) => is_pure(&spread.expr),
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::KeyValue(kv) => is_pure(&kv.value),
                _ => true,
            },
        }),
        Expr::New(new) => {
            matches!(new.callee.as_ref(), Expr::Ident(name) if binding(name) == 0 && PURE_CLASSES.contains(&&*name.sym))
                && all(new.args.as_deref().unwrap_or_default())
        }
        Expr::Call(call) => {
            let Callee::Expr(callee) = &call.callee else { return false };
            matches!(callee.as_ref(), Expr::Ident(name) if PURE_CALLS.contains(&&*name.sym)) && all(&call.args)
        }
        _ => false,
    }
}

/// The statement that `item` is, when it is not an import or an export and JavaScript has it.
fn stmt_of(item: ModuleItem) -> Option<Stmt> {
    match item {
        ModuleItem::Stmt(stmt) if !emit::is_only_type(&stmt) => Some(stmt),
        _ => None,
    }
}

/// Where the names that the module declares are, with their numbers.
fn places_of(ast: &Module) -> HashMap<Span, u32> {
    let mut places = HashMap::new();
    for item in &ast.body {
        let ModuleItem::Stmt(Stmt::Decl(decl)) = item else { continue };
        let mut declared = Vec::new();
        names::of_decl(decl, &mut declared);
        places.extend(declared.iter().map(|name| (name.span, binding(name))));
    }
    places
}
