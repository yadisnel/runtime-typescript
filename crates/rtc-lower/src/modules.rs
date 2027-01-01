//! Modules: one function per module that runs its top level, in post-order of the imports, and the flags
//! of the bindings that something may read before their declaration runs.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use rtc_analysis::Analysis;
use rtc_analysis::compat::Fits;
use rtc_analysis::model::{FunctionId, Model, Node};
use rtc_analysis::parallel::{Workers, in_parallel_by_size};
use rtc_analysis::subst::Env;
use rtc_analysis::uses::{MemberUse, MemberUseKind, Uses};
use rtc_ir::inst::Region;
use rtc_ir::{Declaration, Initializers, Module as IrModule, Op, Program as IrProgram, Suspends, Type};
use rtc_swc::ast::{Class, Constructor, Decl, DefaultDecl, Expr, Function, Ident, ModuleDecl, ModuleItem, Stmt};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::source_map::LineIndex;
use rtc_types::ir::{ModuleIr, Program, SymbolId, SymbolKind};
use rtc_types::walk::{Visit, walk_class, walk_expr, walk_item, walk_module};
use rtc_types::{APPLICATION, FUNCTIONS, File, HANDLE};

use crate::body::{Body, to};
use crate::captures::{Captures, names};
use crate::constants::Written;
use crate::context::{Facts, FunctionCx, Lower, ModuleCx, Notes, Shared, named};
use crate::disposal::Waits;
use crate::functions::Source;
use crate::instances::{Instances, for_requests};
use crate::matches::REGEXPS;
use crate::told::Told;
use crate::unset::Unset;
use crate::{ComptimeCall, Evaluated, Lowered, Options, Unsupported, functions};

/// The module of `JSON`.
const JSON: &str = "rt:lang/json.ts";

/// The module that makes the objects of the formats of `rt:encoding`.
const OBJECTS: &str = "rt:encoding/objects.ts";

pub(crate) type Symbols = HashMap<(usize, Span), SymbolId>;

/// Lowers every module of the program of `analysis`.
pub(crate) fn lower(
    mut analysis: Analysis<'_>,
    files: &[File<'_>],
    (options, comptime, workers): (Options, &[ComptimeCall], &dyn Workers),
    symbols: &Symbols,
) -> Lowered {
    let program = analysis.model.program;
    let modules: Vec<&ModuleIr> = program.modules.iter().filter(|m| !m.name.ends_with(".d.ts")).collect();
    let functions = modules.iter().flat_map(|module| function_ids(&analysis.model, module)).collect::<HashMap<_, _>>();
    let (unset, late) = without_value(program, &modules, symbols);
    let mut types = std::mem::take(&mut analysis.mono.types);
    let instances = Instances::new(&analysis, &mut types, &functions.values().copied().collect());
    types.freeze();
    let model = &analysis.model;
    let class_at = program.classes.iter().enumerate().map(|(id, class)| ((class.file, class.decl), id)).collect();
    let facts = Facts {
        program,
        options,
        coverage: crate::coverage::Coverage::for_build(program, options.coverage),
        comptime,
        analysis: &analysis,
        model,
        class_at,
        admitted_by_all: std::iter::repeat_with(OnceLock::new).take(types.count()).collect(),
        fits: Fits::default(),
        types,
        symbols,
        functions,
        written_statics: written_members(model, |_| true),
        written: written(model),
        told: Told::of(model),
        late,
        unset,
        instances,
        parses: program.modules.iter().any(|module| matches!(module.name.as_str(), JSON | OBJECTS | REGEXPS)),
    };
    let initializers = modules.iter().filter(|module| program.runs(module.file));
    let initializers = initializers.map(|m| (initializer(&m.name), model.waits_at_top(m.file))).collect();
    let sizes: Vec<usize> = modules.iter().map(|m| (m.ast.span.hi.0 - m.ast.span.lo.0) as usize).collect();
    let done = in_parallel_by_size(workers, &sizes, |at| lowered(&facts, modules[at], files));
    let (mut out, mut notes) = (Lowered::default(), Notes::default());
    for module in done {
        out.evaluated.extend(module.evaluated);
        out.program.modules.push(module.ir);
        out.unsupported.extend(module.unsupported);
        notes.join(module.notes);
    }
    out.unsupported.extend(notes.views.unsupported());
    out.unsupported.extend(notes.tuple_lists.unsupported(&facts.types));
    crate::shared_values::share(&mut out.program.modules);
    crate::alloc::settle(&mut out.program, &notes.held);
    out.inlined = notes.marks;
    let initializers = started(&mut out.program.modules, initializers);
    Lowered { program: IrProgram { handler: handler(program), initializers, ..out.program }, ..out }
}

/// What the lowering of a module gives.
struct Done {
    ir: IrModule,
    evaluated: Vec<Evaluated>,
    unsupported: Vec<Unsupported>,
    notes: Notes,
}

/// Lowers `module` with nothing of the others but `facts`.
fn lowered(facts: &Facts<'_>, module: &ModuleIr, files: &[File<'_>]) -> Done {
    let shared = Shared::new(facts);
    let mut cx = begin(&shared, module, files);
    cx.module(module);
    let ModuleCx { out: ir, evaluated, unsupported, .. } = cx;
    let evaluated = evaluated.into_iter().map(|(evaluated, _)| evaluated).collect();
    Done { ir, evaluated, unsupported, notes: shared.into_notes() }
}

/// The function that answers a request, when the program serves.
fn handler(program: &Program) -> Option<String> {
    let serves = program.modules.iter().any(|module| module.name == APPLICATION);
    serves.then(|| format!("{APPLICATION}#{HANDLE}"))
}

/// What runs `initializers`, each with whether it waits: a function added to `modules` when one of them does.
fn started(modules: &mut Vec<IrModule>, initializers: Vec<(String, bool)>) -> Initializers {
    if initializers.iter().any(|(_, waits)| *waits) {
        modules.push(start(&initializers));
        return Initializers::Waiting(START.to_owned());
    }
    Initializers::Each(initializers.into_iter().map(|(name, _)| name).collect())
}

/// The function that initializes the modules when one of them waits.
const START: &str = "rt:start#@init";

/// The module of [`START`], which runs `initializers`, each with whether it waits, one after another.
fn start(initializers: &[(String, bool)]) -> IrModule {
    let (name, span) = ("rt:start".to_owned(), rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let mut body = Body::new(span);
    let mut declarations = Vec::new();
    for (function, waits) in initializers {
        let ret = if *waits { Type::promise(Type::Void) } else { Type::Void };
        declarations
            .push(Declaration { name: function.clone(), signature: rtc_ir::Signature::new(Vec::new(), ret.clone()) });
        let call = Op::Call { function: function.clone(), args: Vec::new() };
        if *waits {
            let promise = body.emit(call, ret);
            let next = body.block();
            body.end(Op::Suspend { promise, then: to(next) });
            body.go_to(next);
        } else {
            body.effect(call);
        }
    }
    body.end(Op::Return(None));
    let (params, locals, blocks) = body.finish(&[]).expect("a function without variables");
    // The modules are initialized outside requests, where there is no arena.
    let suspends = Some(Suspends { promise: Some(Region::Heap), state: Region::Heap });
    let ret = Type::promise(Type::Void);
    let function =
        rtc_ir::Function { name: START.to_owned(), params, ret, suspends, span, inlined: Vec::new(), locals, blocks };
    IrModule { name: name.clone(), files: vec![name], declarations, functions: vec![function], ..IrModule::default() }
}

/// The state a module begins its lowering with.
fn begin<'a>(shared: &'a Shared<'a>, module: &ModuleIr, files: &[File<'a>]) -> ModuleCx<'a> {
    let program = shared.model.program;
    let router = program.router.as_deref().filter(|_| module.name == APPLICATION);
    let functions = program.functions.as_ref().filter(|_| module.name == FUNCTIONS).map(|functions| &*functions.text);
    let added = || router.or(functions).unwrap_or_else(|| rtc_types::text_of(&module.name));
    let source = files.get(module.file);
    let text = source.map_or_else(added, |file| file.text);
    ModuleCx {
        shared,
        file: module.file,
        path: source.map_or("", |file| file.name),
        index: LineIndex::new(text),
        captures: Captures::new(shared.model, module, shared.symbols, &shared.unset),
        out: rtc_ir::Module {
            name: module.name.clone(),
            files: vec![module.name.clone()],
            reads_throw: program.has_narrow_lists(),
            ..rtc_ir::Module::default()
        },
        unsupported: Vec::new(),
        names: HashMap::new(),
        class_shapes: HashMap::new(),
        members: HashMap::new(),
        env: Env::new(),
        for_requests: false,
        made: HashSet::new(),
        unforeseen: HashMap::new(),
        short_names: HashMap::new(),
        object_names: HashMap::new(),
        adapters: HashMap::new(),
        open_types: Vec::new(),
        compared: RefCell::default(),
        value_types: HashMap::new(),
        shape_types: HashMap::new(),
        holders: HashMap::new(),
        unfilled: Vec::new(),
        converters: OnceCell::new(),
        evaluated: Vec::new(),
    }
}

/// What each function and each binding of the program uses.
fn all_uses<'m>(model: &'m Model<'_>) -> impl Iterator<Item = &'m Uses<'m>> {
    model.uses.iter().chain(model.binding_uses.values())
}

/// The names of the members the program writes, of those that `counts` takes.
fn written_members(model: &Model<'_>, counts: impl Fn(&MemberUse) -> bool) -> HashSet<String> {
    let uses = all_uses(model).flat_map(|uses| &uses.members);
    uses.filter(|member| member.kind == MemberUseKind::Written && counts(member))
        .map(|member| member.name.clone())
        .collect()
}

/// The properties that the program writes and that a literal may have.
fn written(model: &Model<'_>) -> Written {
    let names = written_members(model, |member| !member.on_instance);
    Written { names, any: all_uses(model).any(|uses| uses.writes_any) }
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

/// The symbol of the default export of `module`.
fn default_symbol(module: &ModuleIr) -> Option<SymbolId> {
    module.export_symbols.iter().find(|(name, _)| name == "default").map(|(_, symbol)| *symbol)
}

/// The functions a module declares at its top level, by their symbols.
fn function_ids(model: &Model<'_>, module: &ModuleIr) -> Vec<(SymbolId, FunctionId)> {
    let id = |function: &Function| model.function_at(Node::new(module.file, function.span));
    declared_functions(model, module)
        .into_iter()
        .filter_map(|(symbol, function)| Some((symbol, id(function)?)))
        .collect()
}

/// The functions a module declares at its top level, with a body, each with its symbol.
fn declared_functions<'p>(model: &Model<'_>, module: &'p ModuleIr) -> Vec<(SymbolId, &'p Function)> {
    let symbol = |ident: &Ident, function: &Function| {
        let id = model.function_at(Node::new(module.file, function.span))?;
        model.function_symbol(module.file, ident, id)
    };
    let declared = |item: &'p ModuleItem| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
            DefaultDecl::Fn(function) => Some((default_symbol(module)?, &*function.function)),
            _ => None,
        },
        item => match declaration(item)? {
            Decl::Fn(f) if f.function.body.is_some() => Some((symbol(&f.ident, &f.function)?, &*f.function)),
            _ => None,
        },
    };
    module.ast.body.iter().filter_map(declared).filter(|(_, function)| function.body.is_some()).collect()
}

impl ModuleCx<'_> {
    fn module(&mut self, module: &ModuleIr) {
        self.unsupported.extend(crate::decorators::unsupported(
            self.file,
            &module.ast,
            self.program().refused.as_deref(),
        ));
        for (symbol, function) in declared_functions(self.shared.model, module) {
            let done = self.declared_function(symbol, function);
            self.unsupported.extend(done.err());
        }
        let (program, file) = (self.program(), self.file);
        for class in (0..program.classes.len()).filter(|class| program.classes[*class].file == file) {
            self.static_functions(class);
            let instances = &self.shared.instances.classes;
            for key in (0..instances.len()).filter(|key| instances[*key].class == class) {
                self.class_functions(key);
            }
        }
        self.env.clear();
        if program.runs(file)
            && let Err(error) = self.top_level(module)
        {
            self.unsupported.push(error);
        }
        self.preparations(module);
    }

    /// Lowers a function with each list of type arguments the program gives it.
    fn declared_function(&mut self, symbol: SymbolId, function: &Function) -> Lower<()> {
        let Some(source) = Source::function(function) else { return Ok(()) };
        let shared = self.shared;
        let instances = shared.functions.get(&symbol).and_then(|id| shared.instances.functions.get(id));
        let id = shared.functions.get(&symbol).copied();
        for (env, name) in instances.into_iter().flatten() {
            let ty = self.instantiated(self.program().symbols[symbol].ty, env, id);
            self.env.clone_from(env);
            let mut done = functions::lower(self, name.clone(), &source, ty, None);
            if done.is_ok() && id.is_some_and(|id| shared.analysis.escape.for_requests.functions.contains(&id)) {
                self.for_requests = true;
                done = functions::lower(self, for_requests(name), &source, ty, None);
                self.for_requests = false;
            }
            self.env.clear();
            done?;
        }
        Ok(())
    }

    /// The function that runs the top level of the module.
    fn top_level(&mut self, module: &ModuleIr) -> Lower<()> {
        let position = self.out.functions.len();
        let name = initializer(&self.out.name);
        let mut function = FunctionCx::new(self, name, Type::Void, module.ast.span);
        if function.cx.shared.model.waits_at_top(module.file) {
            function.wait_in(module.ast.span)?;
        }
        let stmts = module.ast.body.iter().filter_map(|item| match item {
            ModuleItem::Stmt(stmt) => Some(stmt),
            ModuleItem::ModuleDecl(_) => None,
        });
        let waits = function.waits_of(stmts);
        function.items(&module.ast.body, module, waits)?;
        function.body.end(Op::Return(None));
        let done = function.finish(module.ast.span)?;
        self.out.functions.insert(position, done);
        Ok(())
    }
}

impl FunctionCx<'_, '_> {
    /// The statements `items` of the module; what follows a `using` runs before it disposes of its value.
    fn items(&mut self, items: &[ModuleItem], module: &ModuleIr, waits: Option<Waits>) -> Lower<()> {
        for (at, item) in items.iter().enumerate() {
            if let ModuleItem::Stmt(Stmt::Decl(Decl::Using(using))) = item {
                return self.using(using, waits, &|f, waits| f.items(&items[at + 1..], module, waits));
            }
            self.item(item, module)?;
        }
        Ok(())
    }

    pub fn item(&mut self, item: &ModuleItem, module: &ModuleIr) -> Lower<()> {
        match item {
            ModuleItem::Stmt(stmt) => self.stmt(stmt),
            ModuleItem::ModuleDecl(decl) => match decl {
                ModuleDecl::ExportDecl(export) => {
                    // The names and the span of the declaration itself.
                    let stmt = Stmt::Decl(export.decl.clone());
                    self.stmt(&stmt)
                }
                ModuleDecl::Import(_) | ModuleDecl::ExportNamed(_) | ModuleDecl::ExportAll(_) => Ok(()),
                ModuleDecl::ExportDefaultExpr(export) => {
                    let Some(symbol) = default_symbol(module) else {
                        return self.fail(export.span, "a default export without a value");
                    };
                    let value = self.expr(&export.expr)?;
                    self.define(symbol, value, export.span)
                }
                ModuleDecl::ExportDefaultDecl(export) => {
                    let DefaultDecl::Class(class) = &export.decl else { return Ok(()) };
                    self.class_expr(class, default_symbol(module)).map(|_| ())
                }
                other => self.fail(other.span(), "this kind of export"),
            },
        }
    }
}

/// The variables of `modules` declared without a value, and the bindings whose reads check that they have one.
fn without_value(program: &Program, modules: &[&ModuleIr], symbols: &Symbols) -> (Unset, HashSet<SymbolId>) {
    let unset: Unset = modules.iter().flat_map(|m| crate::unset::unset(program, m, symbols)).collect();
    let reads: Vec<Reads<'_>> = modules.iter().map(|module| Reads::new(program, module)).collect();
    // Another module of a cycle can run first, so its top level counts as a function does.
    let elsewhere: HashSet<SymbolId> = reads.iter().flat_map(Reads::of_others).collect();
    let late = modules.iter().zip(&reads).flat_map(|(m, own)| late_bindings(program, m, symbols, (own, &elsewhere)));
    let late = late.chain(unset.keys().copied()).collect();
    (unset, late)
}

/// The bindings of a module that something may read before their declaration runs: one that a function or another
/// module reads, when the module is in an import cycle or runs a call or waits before the declaration.
fn late_bindings(
    program: &Program,
    module: &ModuleIr,
    symbols: &Symbols,
    (own, elsewhere): (&Reads<'_>, &HashSet<SymbolId>),
) -> HashSet<SymbolId> {
    let cyclic = reaches(program, module.file, module.file);
    let mut out = HashSet::new();
    let mut runs_code = cyclic;
    for item in &module.ast.body {
        let mut calls = Calls(false);
        walk_item(&mut calls, item);
        runs_code |= calls.0;
        if runs_code {
            out.extend(bindings(item, module, symbols));
        }
    }
    out.retain(|symbol| own.later.contains(symbol) || (cyclic && elsewhere.contains(symbol)));
    out
}

/// The bindings of a module that have no value until `item` runs.
pub(crate) fn bindings(item: &ModuleItem, module: &ModuleIr, symbols: &Symbols) -> Vec<SymbolId> {
    let idents = match (item, declaration(item)) {
        (_, Some(Decl::Var(vars))) => vars.decls.iter().flat_map(|d| names(&d.name)).collect(),
        (_, Some(Decl::Class(class))) => vec![&class.ident],
        (ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(_)), _) => {
            return default_symbol(module).into_iter().collect();
        }
        (ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)), _) => {
            let class = matches!(export.decl, DefaultDecl::Class(_));
            return default_symbol(module).filter(|_| class).into_iter().collect();
        }
        _ => Vec::new(),
    };
    idents.into_iter().filter_map(|ident| symbols.get(&(module.file, ident.span)).copied()).collect()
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

/// The module bindings that a module reads.
struct Reads<'p> {
    program: &'p Program,
    file: usize,
    /// How many functions the walk is in.
    depth: usize,
    /// The ones its functions read.
    later: HashSet<SymbolId>,
    /// The ones its top level reads.
    first: HashSet<SymbolId>,
}

impl<'p> Reads<'p> {
    fn new(program: &'p Program, module: &ModuleIr) -> Self {
        let mut reads = Self { program, file: module.file, depth: 0, later: HashSet::new(), first: HashSet::new() };
        walk_module(&mut reads, &module.ast);
        reads
    }

    /// The ones that another module declares.
    fn of_others(&self) -> impl Iterator<Item = SymbolId> + '_ {
        let is_other = |symbol: &SymbolId| self.program.symbols[*symbol].file != self.file;
        self.later.iter().chain(&self.first).copied().filter(is_other)
    }

    fn read(&mut self, expr: &Expr) {
        let binding =
            named(self.program, self.file, expr).filter(|s| self.program.symbols[*s].kind == SymbolKind::ModuleBinding);
        let found = if self.depth > 0 { &mut self.later } else { &mut self.first };
        found.extend(binding);
    }
}

impl<'a> Visit<'a> for Reads<'_> {
    fn function(&mut self, function: &'a Function) {
        self.depth += 1;
        rtc_types::walk::walk_function(self, function);
        self.depth -= 1;
    }

    /// The code of a class counts as a function, though its statics run where it is written.
    fn class(&mut self, class: &'a Class) {
        self.depth += 1;
        walk_class(self, class);
        self.depth -= 1;
    }

    fn expr(&mut self, expr: &'a Expr) {
        self.read(expr);
        let inside = usize::from(matches!(expr, Expr::Arrow(_)));
        self.depth += inside;
        walk_expr(self, expr);
        self.depth -= inside;
    }
}

/// Whether the walk met something that runs a function: a call, a `new`, a tagged template or an `await`. What is
/// inside a function does not run where it is written.
struct Calls(bool);

impl<'a> Visit<'a> for Calls {
    fn function(&mut self, _: &'a Function) {}

    fn constructor(&mut self, _: &'a Constructor) {}

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(_) => {}
            Expr::Call(_) | Expr::New(_) | Expr::TaggedTpl(_) | Expr::Await(_) => self.0 = true,
            _ => walk_expr(self, expr),
        }
    }
}
