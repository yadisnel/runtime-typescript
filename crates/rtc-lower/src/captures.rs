//! What the closures of a module capture, and how (009 FR-008): by value when nothing writes the variable after the
//! closure is created, and by a cell that both share otherwise.

use std::collections::{HashMap, HashSet};

use rtc_analysis::collect::field_name;
use rtc_analysis::model::{Model, Param};
use rtc_swc::ast::{
    AssignExpr, AssignTarget, AssignTargetPat, Callee, Class, Constructor, Decl, Expr, ForHead, ForOfStmt, ForStmt,
    Function, Ident, Module, ObjectPatProp, Pat, Prop, PropOrSpread, SimpleAssignTarget, Stmt, UsingDecl, VarDecl,
    VarDeclOrExpr,
};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::well_known;
use rtc_types::ir::{Program, SymbolId, SymbolKind};
use rtc_types::walk::{
    Visit, walk_class, walk_constructor, walk_decl, walk_expr, walk_function, walk_module, walk_stmt,
};

/// When a variable that something may use too early has its first value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// Nothing uses it before.
    Known,
    /// Where it is declared.
    Declared,
    /// Where it is first written: its declaration gives it none.
    Written,
}

/// How a variable that closures share is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The use of a variable that does not start as [`Start::Known`] checks that it has a value.
    pub start: Start,
}

/// The captures of a module.
#[derive(Debug, Default)]
pub(crate) struct Captures {
    /// The variables each function takes from outside, by the span of the function, in the order it names them.
    free: HashMap<Span, Vec<SymbolId>>,
    /// The arrows that use the `this` of the function around them, by their span.
    this: HashSet<Span>,
    /// The name that the code of a class declared in a function has for the class, by the span of the class.
    names: HashMap<Span, SymbolId>,
    /// The variables kept in a cell.
    pub cells: HashMap<SymbolId, Cell>,
}

/// The binding of the class `symbol` that the code of the class sees: another one than `symbol`, which the block around
/// the class has, since it holds the class before the statics run.
pub(crate) fn own_name(program: &Program, symbol: SymbolId) -> SymbolId {
    symbol + program.symbols.len()
}

/// The symbol whose declaration introduces `symbol`: itself, or the class for the name its code sees.
pub(crate) fn declared(program: &Program, symbol: SymbolId) -> SymbolId {
    symbol % program.symbols.len()
}

impl Captures {
    /// The captures of `module`, the module of `file`; `symbols` gives the symbol each declaration introduces.
    pub fn new(model: &Model<'_>, file: usize, module: &Module, symbols: &HashMap<(usize, Span), SymbolId>) -> Self {
        let mut walk = Walk {
            model,
            program: model.program,
            file,
            symbols,
            blank: HashSet::new(),
            closures: Vec::new(),
            functions: Vec::new(),
            loops: Vec::new(),
            block: 0,
            update: false,
            events: Vec::new(),
            this: HashSet::new(),
            classes: Vec::new(),
            names: HashMap::new(),
        };
        walk_module(&mut walk, module);
        walk.resolve()
    }

    /// What the function at `span` takes from outside.
    pub fn of(&self, span: Span) -> &[SymbolId] {
        self.free.get(&span).map_or(&[], Vec::as_slice)
    }

    /// The name the code of the class at `span` has for it.
    pub fn own_name(&self, span: Span) -> Option<SymbolId> {
        self.names.get(&span).copied()
    }

    /// Whether the function at `span` is an arrow that uses the `this` of the one around it.
    pub fn uses_this(&self, span: Span) -> bool {
        self.this.contains(&span)
    }
}

/// The names a pattern declares.
pub(crate) fn names(pat: &Pat) -> Vec<&Ident> {
    match pat {
        Pat::Ident(ident) => vec![&ident.id],
        Pat::Array(array) => array.elems.iter().flatten().flat_map(names).collect(),
        Pat::Rest(rest) => names(&rest.arg),
        Pat::Assign(assign) => names(&assign.left),
        Pat::Object(object) => object
            .props
            .iter()
            .flat_map(|prop| match prop {
                ObjectPatProp::KeyValue(pair) => names(&pair.value),
                ObjectPatProp::Assign(assign) => vec![&assign.key.id],
                ObjectPatProp::Rest(rest) => names(&rest.arg),
            })
            .collect(),
        Pat::Invalid(_) | Pat::Expr(_) => Vec::new(),
    }
}

/// A function met by the walk.
struct Closure {
    span: Span,
    arrow: bool,
    /// When it is created: its own place, or the start of the block for a declaration, which is hoisted.
    created: u32,
    loops: Vec<Span>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Declare,
    Write,
    Read,
}

/// A use of a variable.
struct Event {
    symbol: SymbolId,
    kind: Kind,
    /// When it happens, as a place of the text.
    at: u32,
    /// The functions around it, outer first, by their position in [`Walk::closures`].
    functions: Vec<usize>,
    /// The loops around it, outer first.
    loops: Vec<Span>,
    /// For the name of a class in its own code, how many functions are around it up to the class.
    own: Option<usize>,
    /// Whether it is in the update of a `for`, which writes the variable of the next iteration.
    update: bool,
}

struct Walk<'p> {
    model: &'p Model<'p>,
    program: &'p Program,
    file: usize,
    symbols: &'p HashMap<(usize, Span), SymbolId>,
    /// The variables without a value where they are declared.
    blank: HashSet<SymbolId>,
    closures: Vec<Closure>,
    functions: Vec<usize>,
    loops: Vec<Span>,
    /// The start of the innermost block, where its functions are created.
    block: u32,
    update: bool,
    events: Vec<Event>,
    this: HashSet<Span>,
    /// The classes around the walk that have a name, each with the position of its closure in [`Walk::functions`].
    classes: Vec<(SymbolId, usize)>,
    names: HashMap<Span, SymbolId>,
}

impl Walk<'_> {
    fn event(&mut self, symbol: Option<SymbolId>, kind: Kind, at: u32) {
        let local = |s: &SymbolId| matches!(self.program.symbols[*s].kind, SymbolKind::Local | SymbolKind::Parameter);
        let Some(symbol) = symbol.filter(local).filter(|s| self.has_value(*s)) else { return };
        let (functions, loops) = (self.functions.clone(), self.loops.clone());
        let class = self.classes.iter().rev().find(|(s, _)| *s == symbol).filter(|_| kind != Kind::Declare);
        let own = class.map(|(_, position)| position + 1);
        self.events.push(Event { symbol, kind, at, functions, loops, own, update: self.update });
    }

    /// Whether the program keeps a value for `symbol`: a class that is not declared in a function has none.
    fn has_value(&self, symbol: SymbolId) -> bool {
        let class = self.model.class_of(symbol).and_then(|class| self.model.classes[class].as_ref());
        class.is_none_or(|info| info.is_local)
    }

    fn declare(&mut self, pat: &Pat, at: u32) {
        for ident in names(pat) {
            self.declare_name(ident, at);
        }
    }

    fn declare_name(&mut self, ident: &Ident, at: u32) {
        let symbol = self.symbols.get(&(self.file, ident.span)).copied();
        self.event(symbol, Kind::Declare, at);
    }

    fn use_of(&mut self, ident: &Ident, kind: Kind, at: u32) {
        self.event(self.program.symbol_of(self.file, ident), kind, at);
    }

    fn declare_vars(&mut self, decl: &VarDecl) {
        for declarator in &decl.decls {
            self.declare(&declarator.name, declarator.span.hi.0);
        }
        let symbols = blanks(self.program, self.file, self.symbols, decl);
        self.blank.extend(symbols);
    }

    fn declare_using(&mut self, using: &UsingDecl) {
        for declarator in &using.decls {
            self.declare(&declarator.name, declarator.span.hi.0);
        }
    }

    /// Walks a function created at `created`.
    fn enter(&mut self, span: Span, created: u32, params: &[&Pat], walk: impl FnOnce(&mut Self)) {
        self.closures.push(Closure { span, arrow: false, created, loops: self.loops.clone() });
        self.functions.push(self.closures.len() - 1);
        let block = std::mem::replace(&mut self.block, span.lo.0 + 1);
        for param in params {
            self.declare(param, span.lo.0);
        }
        walk(self);
        self.block = block;
        self.functions.pop();
    }

    /// A use of `this`, which the arrows around it take from outside.
    fn use_this(&mut self) {
        let around = self.functions.iter().rev().map(|id| &self.closures[*id]);
        self.this.extend(around.take_while(|c| c.arrow).map(|c| c.span));
    }

    /// Walks a class, whose environment captures what its code uses: one more function around that code. `name` is the
    /// one its code has for it.
    fn class_code(&mut self, class: &Class, name: Option<&Ident>) {
        let symbol = name.and_then(|ident| self.symbols.get(&(self.file, ident.span)).copied());
        self.names.extend(symbol.map(|symbol| (class.span, symbol)));
        let depth = self.classes.len();
        self.classes.extend(symbol.map(|symbol| (symbol, self.functions.len())));
        self.enter(class.span, class.span.lo.0, &[], |w| walk_class(w, class));
        self.classes.truncate(depth);
    }

    fn within_loop(&mut self, span: Span, walk: impl FnOnce(&mut Self)) {
        self.loops.push(span);
        walk(self);
        self.loops.pop();
    }

    fn for_loop(&mut self, stmt: &ForStmt) {
        match &stmt.init {
            Some(VarDeclOrExpr::VarDecl(decl)) => {
                self.declare_vars(decl);
                decl.decls.iter().filter_map(|d| d.init.as_deref()).for_each(|e| self.expr(e));
            }
            Some(VarDeclOrExpr::UsingDecl(using)) => {
                self.declare_using(using);
                using.decls.iter().filter_map(|d| d.init.as_deref()).for_each(|e| self.expr(e));
            }
            Some(VarDeclOrExpr::Expr(expr)) => self.expr(expr),
            None => {}
        }
        stmt.test.iter().for_each(|e| self.expr(e));
        self.update = true;
        stmt.update.iter().for_each(|e| self.expr(e));
        self.update = false;
        self.stmt(&stmt.body);
    }

    fn for_of(&mut self, stmt: &ForOfStmt) {
        let head = stmt.left.span().hi.0;
        let decls = match &stmt.left {
            ForHead::VarDecl(decl) => decl.decls.as_slice(),
            ForHead::UsingDecl(decl) => decl.decls.as_slice(),
            ForHead::Pat(_) => &[],
        };
        for declarator in decls {
            self.declare(&declarator.name, head);
        }
        if let ForHead::Pat(pat) = &stmt.left {
            self.written(pat, head);
            self.pat(pat);
        }
        self.expr(&stmt.right);
        self.stmt(&stmt.body);
    }

    /// The names a pattern assigns to.
    fn written(&mut self, pat: &Pat, at: u32) {
        for ident in names(pat) {
            self.use_of(ident, Kind::Write, at);
        }
    }

    fn assign(&mut self, assign: &AssignExpr) {
        let at = assign.span.hi.0;
        match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Ident(target)) => self.use_of(&target.id, Kind::Write, at),
            AssignTarget::Pat(AssignTargetPat::Array(array)) => self.written(&Pat::Array(array.clone()), at),
            AssignTarget::Pat(AssignTargetPat::Object(object)) => self.written(&Pat::Object(object.clone()), at),
            AssignTarget::Simple(_) | AssignTarget::Pat(AssignTargetPat::Invalid(_)) => {}
        }
    }

    /// The captures the events show.
    fn resolve(self) -> Captures {
        let declarations = self.events.iter().filter(|e| e.kind == Kind::Declare);
        let declared: HashMap<SymbolId, &Event> = declarations.map(|e| (e.symbol, e)).collect();
        let mut out = Captures { this: self.this, names: self.names, ..Captures::default() };
        let mut captured: HashMap<SymbolId, Vec<usize>> = HashMap::new();
        for event in &self.events {
            if let Some(position) = event.own {
                for function in &event.functions[position..] {
                    let free = out.free.entry(self.closures[*function].span).or_default();
                    let name = own_name(self.program, event.symbol);
                    if !free.contains(&name) {
                        free.push(name);
                    }
                }
                continue;
            }
            let Some(declaration) = declared.get(&event.symbol) else { continue };
            let inner = &event.functions[declaration.functions.len()..];
            let Some(outer) = inner.first() else { continue };
            captured.entry(event.symbol).or_default().push(*outer);
            for function in inner {
                let free = out.free.entry(self.closures[*function].span).or_default();
                if !free.contains(&event.symbol) {
                    free.push(event.symbol);
                }
            }
        }
        for event in self.events.iter().filter(|e| e.kind != Kind::Read) {
            let Some(ids) = captured.get(&event.symbol) else { continue };
            let declaration = declared[&event.symbol];
            let closures: Vec<&Closure> = ids.iter().map(|id| &self.closures[*id]).collect();
            if closures.iter().any(|closure| after(event, closure, declaration)) {
                let is_early = closures.iter().any(|c| c.created < declaration.at);
                let start = match (self.blank.contains(&event.symbol), is_early) {
                    (true, _) => Start::Written,
                    (false, true) => Start::Declared,
                    (false, false) => Start::Known,
                };
                out.cells.insert(event.symbol, Cell { start });
            }
        }
        out
    }
}

/// The variables of `decl` that have no value until something writes them. One whose type has `undefined` starts with it.
pub(crate) fn blanks(
    program: &Program,
    file: usize,
    symbols: &HashMap<(usize, Span), SymbolId>,
    decl: &VarDecl,
) -> Vec<SymbolId> {
    let without = decl.decls.iter().filter(|declarator| declarator.init.is_none() && !decl.declare);
    let declared = without.flat_map(|declarator| names(&declarator.name));
    let found = declared.filter_map(|ident| symbols.get(&(file, ident.span)).copied());
    found
        .filter(|symbol| !program.types.members(program.symbols[*symbol].ty).contains(&well_known::UNDEFINED))
        .collect()
}

/// Whether the write `event` can happen after `closure` captured the variable of `declaration`. The functions of a block
/// are created at the same place, one after the other, so each one is written after the closures of the others.
fn after(event: &Event, closure: &Closure, declaration: &Event) -> bool {
    if event.functions.len() > declaration.functions.len() || event.at >= closure.created {
        return true;
    }
    let repeats = event.loops.iter().any(|l| closure.loops.contains(l) && !declaration.loops.contains(l));
    // The update of a `for` writes the variable of the next iteration, which is another one.
    repeats && !event.update
}

impl<'a> Visit<'a> for Walk<'_> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Block(block) => {
                let outer = std::mem::replace(&mut self.block, block.span.lo.0);
                walk_stmt(self, stmt);
                self.block = outer;
            }
            Stmt::For(inner) => self.within_loop(inner.span, |w| w.for_loop(inner)),
            Stmt::ForOf(inner) => self.within_loop(inner.span, |w| w.for_of(inner)),
            Stmt::While(_) | Stmt::DoWhile(_) => self.within_loop(stmt.span(), |w| walk_stmt(w, stmt)),
            Stmt::Try(inner) => {
                if let Some(param) = inner.handler.as_ref().and_then(|h| h.param.as_ref()) {
                    self.declare(param, param.span().lo.0);
                }
                walk_stmt(self, stmt);
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Fn(function) => self.declare_name(&function.ident, self.block),
            Decl::Var(vars) => self.declare_vars(vars),
            Decl::Class(class) => self.declare_name(&class.ident, class.class.span.hi.0),
            Decl::Using(using) => self.declare_using(using),
            _ => {}
        }
        if let Decl::Class(class) = decl {
            return self.class_code(&class.class, Some(&class.ident));
        }
        walk_decl(self, decl);
    }

    fn class(&mut self, class: &'a Class) {
        self.class_code(class, None);
    }

    fn function(&mut self, function: &'a Function) {
        let params: Vec<&Pat> = function.params.iter().map(|p| &p.pat).collect();
        self.enter(function.span, self.block, &params, |w| walk_function(w, function));
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        self.enter(constructor.span, constructor.span.lo.0, &[], |w| {
            for param in constructor.params.iter().map(rtc_analysis::collect::constructor_param) {
                match param {
                    Param::Pattern(pat) => w.declare(pat, constructor.span.lo.0),
                    param => field_name(&param).into_iter().for_each(|b| w.declare_name(&b.id, constructor.span.lo.0)),
                }
            }
            walk_constructor(w, constructor);
        });
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(ident) => self.use_of(ident, Kind::Read, ident.span.lo.0),
            Expr::Arrow(arrow) => {
                let params: Vec<&Pat> = arrow.params.iter().collect();
                return self.enter(arrow.span, arrow.span.lo.0, &params, |w| {
                    w.closures.iter_mut().rev().take(1).for_each(|c| c.arrow = true);
                    walk_expr(w, expr);
                });
            }
            Expr::Class(class) => return self.class_code(&class.class, class.ident.as_ref()),
            Expr::This(_) | Expr::SuperProp(_) => self.use_this(),
            Expr::Call(call) if matches!(call.callee, Callee::Super(_)) => self.use_this(),
            Expr::Fn(function) => {
                let inner = &function.function;
                if let Some(name) = &function.ident {
                    self.declare_name(name, inner.span.lo.0);
                }
                let params: Vec<&Pat> = inner.params.iter().map(|p| &p.pat).collect();
                return self.enter(inner.span, inner.span.lo.0, &params, |w| walk_function(w, inner));
            }
            Expr::Assign(assign) => self.assign(assign),
            Expr::Update(update) => {
                if let Expr::Ident(ident) = &*update.arg {
                    self.use_of(ident, Kind::Write, update.span.hi.0);
                }
            }
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::Shorthand(ident) = &**prop
                    {
                        self.use_of(ident, Kind::Read, ident.span.lo.0);
                    }
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}
