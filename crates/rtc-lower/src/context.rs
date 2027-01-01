//! What the lowering of a module and of one of its functions keep while they work.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use rtc_analysis::Analysis;
use rtc_analysis::compat::Fits;
use rtc_analysis::model::{ClassId, FunctionId, Model};
use rtc_analysis::shapes::ShapeId;
use rtc_analysis::subst::Env;
use rtc_ir::{Function, Module, Op, Type, Value};
use rtc_swc::ast::{Expr, Ident};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::source_map::LineIndex;
use rtc_types::fast_hash::Map;
use rtc_types::intern::{Interner, TypeId};
use rtc_types::ir::{Program, SymbolId, SymbolKind};
use rtc_types::lists::Lists;

use crate::alloc::Held;
use crate::assign::written_name;
use crate::body::{Body, Var};
use crate::captures::Captures;
use crate::class_env::ClassRef;
use crate::classes::{Callable, SlotMember};
use crate::constants::Written;
use crate::exceptions::Cleanup;
use crate::inline::Marks;
use crate::instances::{ClassKey, Instances};
use crate::iterable_views::Views;
use crate::places::Place;
use crate::shape_walk::Objects;
use crate::told::Told;
use crate::tuple_lists::TupleLists;
use crate::unforeseen::Known;
use crate::unset::Unset;
use crate::{Options, Unsupported, runtime};

/// The result of lowering a construct.
pub(crate) type Lower<T> = Result<T, Unsupported>;

/// What the lowering knows of the whole program, which no module changes.
pub(crate) struct Facts<'a> {
    pub program: &'a Program,
    pub options: Options,
    /// The places that the build counts, when it counts them.
    pub coverage: Option<crate::coverage::Coverage>,
    /// Its calls of `comptime`.
    pub comptime: &'a [crate::ComptimeCall],
    /// What the analysis says of it.
    pub analysis: &'a Analysis<'a>,
    /// Its functions and its classes.
    pub model: &'a Model<'a>,
    /// Its classes and its functions with their type arguments.
    pub instances: Instances,
    /// Its types, frozen, with those the type arguments make.
    pub types: Interner,
    /// The shapes that the values of each of those types may have, by its number, once a module asks.
    pub admitted_by_all: Vec<OnceLock<Arc<[ShapeId]>>>,
    /// What those types say of the types of the properties.
    pub fits: Fits,
    /// The symbol declared by the name at each span.
    pub symbols: &'a HashMap<(usize, Span), SymbolId>,
    /// The class declared by the name, or without one the class, at each span.
    pub class_at: HashMap<(usize, Span), ClassId>,
    /// The functions declared at the top level of a module.
    pub functions: HashMap<SymbolId, FunctionId>,
    /// The names of the static fields the program writes.
    pub written_statics: HashSet<String>,
    /// The properties that the program writes and that a literal may have.
    pub written: Written,
    /// What the program asks its type guards about.
    pub told: Told,
    /// The module bindings that something may read before their declaration runs.
    pub late: HashSet<SymbolId>,
    /// The variables declared without a value.
    pub unset: Unset,
    /// Whether the program has a module that makes objects of any keys, as `JSON.parse` does.
    pub parses: bool,
}

/// A type with the type arguments that it names; none where nothing is generic.
type Asked = (TypeId, Option<Vec<(u32, TypeId)>>);

/// What the code of a module reads and notes while it is lowered. Each module has its own, which begins the same for
/// all of them, so the IR of one does not depend on the others nor on the threads.
pub(crate) struct Shared<'a> {
    facts: &'a Facts<'a>,
    /// The types of the program, with those the module makes.
    pub types: RefCell<Interner>,
    /// What the objects the lowering adds hold.
    pub held: RefCell<Held>,
    /// The lists it sees as an `Iterable`.
    pub views: RefCell<Views>,
    /// The tuples given as arrays, and what would show that those are copies.
    pub tuple_lists: RefCell<TupleLists>,
    /// The types a list may be seen as.
    pub lists: RefCell<Lists>,
    /// The calls that are inlined.
    pub marks: RefCell<Marks>,
    /// The shapes that the values of each type of the module asked about may have.
    pub admitted: RefCell<HashMap<TypeId, Arc<[ShapeId]>>>,
    /// What the types of the module say of the types of the properties.
    pub fits: Fits,
    /// The shapes whose objects have the property of each name asked about.
    pub having: RefCell<HashMap<String, Arc<[ShapeId]>>>,
    /// What each type is with the type arguments that it was asked for with.
    pub concrete: RefCell<Map<Asked, TypeId>>,
}

impl<'a> Shared<'a> {
    pub fn new(facts: &'a Facts<'a>) -> Self {
        Self {
            facts,
            types: RefCell::new(facts.types.clone()),
            held: RefCell::default(),
            views: RefCell::default(),
            tuple_lists: RefCell::default(),
            lists: RefCell::default(),
            marks: RefCell::new(Marks::of_build(facts.options.release)),
            admitted: RefCell::default(),
            fits: Fits::default(),
            having: RefCell::default(),
            concrete: RefCell::default(),
        }
    }

    /// The types of the program, without those of the module.
    pub fn types_of_all(&self) -> &Interner {
        &self.facts.types
    }

    /// What [`Self::types_of_all`] say of the types of the properties.
    pub fn fits_of_all(&self) -> &Fits {
        &self.facts.fits
    }

    /// What the module noted.
    pub fn into_notes(self) -> Notes {
        let mut tuple_lists = self.tuple_lists.into_inner();
        tuple_lists.note_types(&self.types.into_inner());
        Notes {
            held: self.held.into_inner(),
            views: self.views.into_inner(),
            tuple_lists,
            marks: self.marks.into_inner(),
        }
    }
}

impl<'a> Deref for Shared<'a> {
    type Target = Facts<'a>;

    fn deref(&self) -> &Facts<'a> {
        self.facts
    }
}

/// What the modules note for the whole program.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    pub held: Held,
    pub views: Views,
    pub tuple_lists: TupleLists,
    pub marks: Marks,
}

impl Notes {
    /// Adds what the next module, in their order, notes.
    pub fn join(&mut self, next: Self) {
        self.held.join(next.held);
        self.views.join(next.views);
        self.tuple_lists.join(next.tuple_lists);
        self.marks.join(next.marks);
    }
}

/// The state of a module.
pub(crate) struct ModuleCx<'a> {
    pub shared: &'a Shared<'a>,
    pub file: usize,
    /// The path of its source from the folder of the project.
    pub path: &'a str,
    pub index: LineIndex<'a>,
    pub captures: Captures,
    pub out: Module,
    pub unsupported: Vec<Unsupported>,
    /// How many functions have each name the module gave, to tell apart those with the same one.
    pub names: HashMap<String, usize>,
    /// The shape of the instances of each class the module uses.
    pub class_shapes: HashMap<ClassKey, u32>,
    /// The members of those classes that were asked for without type arguments of a call while no type was open. Each
    /// use of an object asks for the member that it calls.
    pub members: HashMap<SlotMember, Callable>,
    /// The type arguments in force in the code being lowered.
    pub env: Env,
    /// Whether the function being lowered is the version for requests of one that has two.
    pub for_requests: bool,
    /// The functions made so far for the values that need one.
    pub made: HashSet<String>,
    /// The functions that read and write the fields of the objects of any shape, each with the places it knows.
    pub unforeseen: Known,
    /// The place of each type in the names of those functions.
    pub short_names: HashMap<TypeId, usize>,
    /// The place in those names of what is known of the objects of some types.
    pub object_names: HashMap<Objects, usize>,
    /// The functions that call one of a signature through another, by both.
    pub adapters: HashMap<String, String>,
    /// The types whose IR type is being found, outermost first.
    pub open_types: Vec<TypeId>,
    /// The types that `fits_held` compares now, a member and its target.
    pub compared: RefCell<Vec<(Type, Type)>>,
    /// The IR type of each concrete type that was asked for while none of those was open. A type with many properties
    /// is asked for by each function that reads one of its objects.
    pub value_types: HashMap<TypeId, Type>,
    /// The IR type of each shape with the types of its own properties, when no type argument in force changes them.
    pub shape_types: HashMap<ShapeId, Type>,
    /// The shape that holds a value of each type that names itself.
    pub holders: HashMap<TypeId, u32>,
    /// The types of those shapes that have no field yet.
    pub unfilled: Vec<TypeId>,
    /// Whether the objects of each shape of the program have a `toJSON`, once something asks for it.
    pub converters: OnceCell<Vec<bool>>,
    /// The functions made so far for the calls of `comptime`, each with the type arguments in force.
    pub evaluated: Vec<(crate::Evaluated, Env)>,
}

/// What `this` is in a function: a value, or a field of the environment of an arrow.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Receiver {
    Value(Value),
    Captured(u32),
}

/// The class a function is a member of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scope {
    /// The class `this` is, or is an object of.
    pub class: ClassId,
    /// The class whose code it is: an ancestor of `class` in the copy of an inherited static function.
    pub home: ClassId,
    /// The class with its type arguments; none in a static member.
    pub key: Option<ClassKey>,
    pub is_static: bool,
}

/// A statement a `break` or a `continue` can name.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub labels: Vec<String>,
    pub break_to: rtc_ir::BlockId,
    /// Where `continue` goes; none for a `switch` or a labelled block.
    pub continue_to: Option<rtc_ir::BlockId>,
    /// Whether a `break` without a label ends it.
    pub plain: bool,
}

/// The state of a function.
pub(crate) struct FunctionCx<'m, 'a> {
    pub cx: &'m mut ModuleCx<'a>,
    pub body: Body,
    /// The expression being lowered.
    pub source: Span,
    pub name: String,
    /// Where each symbol of the function lives.
    pub places: HashMap<SymbolId, Place>,
    /// The type of its result; for an `async` function, that of the value of its promise, and for the body of a
    /// generator, that of its `return`.
    pub ret: Type,
    /// For an `async` function or the body of a generator, where its promise and its state go.
    pub suspends: Option<rtc_ir::Suspends>,
    /// For the body of a generator, what goes on with it.
    pub turns: Option<crate::generators::Turns>,
    /// The types of the promises it returns, for [`Exit::Follow`](crate::exceptions::Exit).
    pub followed: Vec<Type>,
    pub targets: Vec<Target>,
    /// The `finally` blocks around the code being lowered, outermost first.
    pub cleanups: Vec<Cleanup>,
    /// The strings that the loops around are building: what holds the text of each variable, and its region.
    pub buffers: HashMap<SymbolId, (Var, i64)>,
    /// The labels of the statement being lowered.
    pub labels: Vec<String>,
    /// The environment of a closure.
    pub env: Option<Value>,
    /// The instance the function runs on.
    pub this: Option<Receiver>,
    pub scope: Option<Scope>,
    /// The tuples and the empty arrays of literals that nothing else has yet, with where they go.
    pub fresh: HashMap<Value, rtc_analysis::escape::Region>,
    /// The values that a group of a match may be, each with the list it was read from and its place there, if the code
    /// knows them.
    pub groups: HashMap<Value, Option<(Value, Value)>>,
    /// The objects that a `new` made, with their class: no subclass of it.
    pub exact: HashMap<Value, ClassKey>,
    /// The constants that hold one of them.
    pub exact_vars: HashMap<Var, ClassKey>,
    /// The objects that are no list: those of a literal, and those that a question to the runtime found to be none, in
    /// the code that runs then.
    pub no_lists: HashSet<Value>,
    /// Whether the code being lowered is for one of several classes that an object may be of. The types do not say which,
    /// so a value that such a class does not take is of no use there: the object is of another one.
    pub is_guessed: bool,
    /// The classes that a pattern takes apart.
    pub classes: HashMap<Value, ClassRef>,
    /// The values that surely point to an object made here in the frame or in the arena.
    pub local: HashSet<Value>,
}

/// The symbol that `symbol` stands for, with its imports followed.
fn resolved(program: &Program, mut symbol: SymbolId) -> SymbolId {
    while let Some(target) = program.symbols[symbol].target {
        symbol = target;
    }
    symbol
}

/// The symbol a name of `file` refers to, the exported one for an import; none for a name of the environment, which no
/// module of the program defines.
fn referred(program: &Program, file: usize, ident: &Ident) -> Option<SymbolId> {
    let symbol = resolved(program, program.symbol_of(file, ident)?);
    program.module(program.symbols[symbol].file).map(|_| symbol)
}

/// The symbol `expr`, an expression of `file`, names: see [`ModuleCx::named`].
pub(crate) fn named(program: &Program, file: usize, expr: &Expr) -> Option<SymbolId> {
    match expr {
        Expr::Ident(ident) => referred(program, file, ident),
        Expr::Member(member) => {
            // The object may be a member too: a module exports another one with `export * as`.
            let module = program.symbols[named(program, file, &member.obj)?].namespace?;
            let name = written_name(&member.prop)?;
            let exports = &program.module(module)?.export_symbols;
            exports.iter().find(|(n, _)| *n == name).map(|(_, symbol)| resolved(program, *symbol))
        }
        _ => None,
    }
}

impl<'a> ModuleCx<'a> {
    pub fn program(&self) -> &'a Program {
        self.shared.program
    }

    /// The offset in the text that was written of the byte at `offset` of the one that is compiled.
    fn written_at(&self, offset: u32) -> u32 {
        self.program().written_at(self.file, offset)
    }

    /// The place of `span` in the source; the positions of the parser start at 1.
    pub fn span(&self, span: Span) -> rtc_ir::Span {
        let position = self.index.position(self.written_at(span.lo.0.saturating_sub(1)));
        rtc_ir::Span { file: 0, line: position.line, column: position.column, call: 0 }
    }

    pub fn fail<T>(&self, span: Span, what: impl Into<String>) -> Lower<T> {
        Err(Unsupported { file: self.file, span, what: what.into() })
    }

    /// The symbol a declaration introduces.
    pub fn declared(&self, ident: &Ident) -> Lower<SymbolId> {
        let symbol = self.shared.symbols.get(&(self.file, ident.span)).copied();
        symbol.map_or_else(|| self.fail(ident.span, format!("the declaration of `{}`", ident.sym)), Ok)
    }

    /// The symbol a name refers to, the exported one for an import.
    pub fn referred(&self, ident: &Ident) -> Option<SymbolId> {
        referred(self.program(), self.file, ident)
    }

    /// The symbol `expr` names: a name, or a member of a module imported with `import * as`.
    pub fn named(&self, expr: &Expr) -> Option<SymbolId> {
        named(self.program(), self.file, expr)
    }

    /// Whether the symbol is a function declared at the top level of a module.
    pub fn is_function(&self, symbol: SymbolId) -> bool {
        self.shared.functions.contains_key(&symbol)
    }

    /// The name of the function `callee` reads when a module of the toolchain declares it without a body.
    pub fn runtime_name(&self, callee: &Expr) -> Option<String> {
        let symbol = self.named(callee).filter(|symbol| self.shared.model.class_of(*symbol).is_none())?;
        let info = &self.program().symbols[symbol];
        // A variable of those modules may hold a function too, and something declares it.
        let is_native = info.kind == SymbolKind::ModuleBinding
            && self.shared.model.owner(symbol).is_none()
            && self.program().declares_natives(info.file);
        is_native.then(|| info.name.clone())
    }

    /// Whether `pat` declares a binding of the module that nothing uses and whose value runs no code: the analysis
    /// leaves out what only it uses.
    pub fn is_unused(&self, pat: &rtc_swc::ast::Pat) -> bool {
        let rtc_swc::ast::Pat::Ident(name) = pat else { return false };
        let Ok(symbol) = self.declared(&name.id) else { return false };
        self.shared.model.binding_uses.contains_key(&symbol) && !self.shared.analysis.live.bindings.contains(&symbol)
    }

    /// The name of a symbol of a module in the program.
    pub fn global_name(&self, symbol: SymbolId) -> String {
        let info = &self.program().symbols[symbol];
        let module = self.program().module(info.file).map_or("", |m| m.name.as_str());
        format!("{module}#{}", info.name)
    }

    /// The number of the global of `name` in this module, which declares it the first time.
    pub fn global(&mut self, name: String, ty: Type, external: bool) -> u32 {
        let found = self.out.globals.iter().position(|g| g.name == name);
        let index = found.unwrap_or_else(|| {
            self.out.globals.push(rtc_ir::Global { name, ty, external });
            self.out.globals.len() - 1
        });
        crate::ssa::index(index)
    }

    /// A name of `ty` for the functions of this module, by the order in which it asks for them: a program that gives
    /// the checker more types keeps the names, and so its objects in the cache.
    pub fn short_name(&mut self, ty: TypeId) -> String {
        let next = self.short_names.len();
        format!("t{}", self.short_names.entry(ty).or_insert(next))
    }

    /// The names of `types` for a function that goes through a value of type `ty`. The code for an object of a type
    /// that the IR does not tell is in what is known of it, so the types that say the same share one function: with the
    /// shapes of a whole program in it, one for each type was most of the code of the program.
    pub fn names_of(&mut self, ty: &Type, types: &[TypeId]) -> Vec<String> {
        if *ty != Type::Ptr {
            return types.iter().map(|ty| self.short_name(*ty)).collect();
        }
        let objects = self.objects_of(types);
        let next = self.object_names.len();
        vec![format!("o{}", self.object_names.entry(objects).or_insert(next))]
    }

    /// A name for a function that no other function of the module has.
    pub fn unique_name(&mut self, name: String) -> String {
        let is_taken = self.shared.instances.is_name(&name);
        let count = self.names.entry(name.clone()).or_insert(usize::from(is_taken));
        *count += 1;
        if *count == 1 { name } else { format!("{name}@{count}") }
    }

    /// Declares the function `name` of another module.
    pub fn declare(&mut self, name: &str, signature: rtc_ir::Signature) {
        if !self.out.declarations.iter().any(|d| d.name == name) {
            self.out.declarations.push(rtc_ir::Declaration { name: name.to_owned(), signature });
        }
    }
}

impl<'m, 'a> FunctionCx<'m, 'a> {
    pub fn new(cx: &'m mut ModuleCx<'a>, name: String, ret: Type, span: Span) -> Self {
        let mut body = Body::new(cx.span(span));
        body.reads_throw = cx.out.reads_throw;
        Self {
            cx,
            body,
            source: span,
            name,
            places: HashMap::new(),
            ret,
            suspends: None,
            turns: None,
            followed: Vec::new(),
            targets: Vec::new(),
            cleanups: Vec::new(),
            buffers: HashMap::new(),
            local: HashSet::new(),
            labels: Vec::new(),
            env: None,
            this: None,
            scope: None,
            fresh: HashMap::new(),
            groups: HashMap::new(),
            exact: HashMap::new(),
            exact_vars: HashMap::new(),
            no_lists: HashSet::new(),
            is_guessed: false,
            classes: HashMap::new(),
        }
    }

    pub fn fail<T>(&self, span: Span, what: impl Into<String>) -> Lower<T> {
        self.cx.fail(span, what)
    }

    /// Runs `lower` with the place of `span` for its instructions, and goes back to the one before.
    pub fn at<T>(&mut self, span: Span, lower: impl FnOnce(&mut Self) -> Lower<T>) -> Lower<T> {
        let before = std::mem::replace(&mut self.body.span, self.cx.span(span));
        let around = std::mem::replace(&mut self.source, span);
        let out = lower(self);
        (self.body.span, self.source) = (before, around);
        out
    }

    /// The checker's type of `expr`, with the type arguments in force.
    pub fn checked(&self, expr: &Expr) -> Lower<TypeId> {
        let ty = self.cx.program().type_of(self.cx.file, expr);
        ty.map_or_else(|| self.fail(expr.span(), "an expression without a type"), |ty| Ok(self.cx.concrete(ty)))
    }

    /// The IR type of `expr`. A generic method read as a value has the type arguments that its place gives it.
    pub fn type_at(&mut self, expr: &Expr) -> Lower<Type> {
        let ty = self.checked(expr)?;
        let ty = match expr {
            Expr::Member(member) => self.cx.called_with(ty, &self.cx.given(member.span), member.span),
            _ => ty,
        };
        self.cx.value_type(ty, expr.span())
    }

    /// The type of `value`.
    pub fn ty(&self, value: Value) -> Type {
        self.body.type_of(value).clone()
    }

    /// Calls a runtime function; the `undefined` value for one that returns nothing.
    pub fn call_runtime(&mut self, name: &str, args: Vec<Value>) -> Value {
        let ret = runtime::declare(&mut self.cx.out, name);
        self.call_op(Op::CallRuntime { function: name.to_owned(), args }, ret)
    }

    /// Adds a call that gives a `ret`.
    pub fn call_op(&mut self, op: Op, ret: Type) -> Value {
        match &op {
            Op::Call { function, .. } => self.mark_call(function),
            Op::CallIndirect { .. } => self.mark_call_of_value(),
            _ => {}
        }
        if ret == Type::Void {
            self.body.effect(op);
            return self.undefined();
        }
        self.body.emit(op, ret)
    }

    pub fn undefined(&mut self) -> Value {
        self.body.emit(Op::Undefined, Type::Undefined)
    }

    pub fn boolean(&mut self, value: bool) -> Value {
        self.int(Type::I1, i64::from(value))
    }

    pub fn int(&mut self, ty: Type, value: i64) -> Value {
        self.body.emit(Op::Iconst { ty: ty.clone(), value }, ty)
    }

    pub fn number(&mut self, value: f64) -> Value {
        self.body.emit(Op::Fconst { ty: Type::F64, bits: value.to_bits() }, Type::F64)
    }

    pub fn string(&mut self, value: &str) -> Value {
        self.body.emit(Op::Strconst(value.into()), Type::Str)
    }

    /// The function in SSA form.
    pub fn finish(self, span: Span) -> Lower<Function> {
        let at = self.cx.span(span);
        let named = self.named();
        let suspends = self.suspends;
        let ret = match self.turns {
            Some(turns) => Type::Closure(Box::new(turns.resume)),
            None if suspends.is_some() => Type::promise(self.ret),
            None => self.ret,
        };
        let name = self.name;
        let (params, locals, blocks) = match self.body.finish(&named) {
            Ok(done) => done,
            Err(var) => return self.cx.fail(span, format!("variable {} read before it has a value", var.0)),
        };
        Ok(Function { name, params, ret, suspends, span: at, inlined: Vec::new(), locals, blocks })
    }

    /// Whether the symbol is a binding of a function, and not of a module.
    pub fn is_local(&self, symbol: SymbolId) -> bool {
        let symbol = crate::captures::declared(self.cx.program(), symbol);
        matches!(self.cx.program().symbols[symbol].kind, SymbolKind::Local | SymbolKind::Parameter)
    }
}
