//! The typed IR handed to the analysis (`contracts/typed-ir.md`): the modules with their syntax
//! trees, in initialization order, the symbols, the types, and side tables that give each
//! expression its type after narrowing, each name reference its symbol and each call its resolved callee. The nodes
//! keep their spans, which key the tables.

pub use crate::enum_objects::EnumIr;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::mem::Discriminant;

use rtc_swc::ast::{CallExpr, Expr, Ident, Module};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::order::Order;

use crate::application::APPLICATION;
use crate::intern::{Interner, Property, Signature, Type, TypeId, well_known};
use crate::lang_kinds::KindCall;
use crate::library::ERRORS_NAME;
use crate::wire::WireForm;

use crate::lang_generators::Delegation;
pub use crate::lang_generators::Generators;
pub use crate::lang_thenables::Thenables;

/// The index of a symbol in [`Program::symbols`].
pub type SymbolId = usize;

/// What a symbol is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolKind {
    /// A binding inside a function or a block.
    Local,
    /// A parameter.
    Parameter,
    /// A binding at the top level of a module.
    ModuleBinding,
    /// A name an import binds; its target is the exported symbol.
    Import,
    /// A member of a class, with its declaring type.
    ClassMember,
    /// A member of an enum, with its declaring type.
    EnumMember,
}

/// A symbol of the program.
#[derive(Clone, Debug)]
pub struct SymbolInfo {
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: SymbolKind,
    /// The index of its module's file.
    pub file: usize,
    /// The span of its name at the declaration.
    pub decl: Span,
    /// Its declared or inferred type.
    pub ty: TypeId,
    /// For a member, the type that declares it.
    pub declaring_type: Option<TypeId>,
    /// For an import, the symbol it binds to, when the module exports one.
    pub target: Option<SymbolId>,
    /// For the object of a module (`import * as ns`, `export * as ns`), the file of that module.
    pub namespace: Option<usize>,
}

/// The function a call resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callee {
    /// A declared function.
    Function(SymbolId),
    /// A method, with the type of its receiver.
    Method {
        /// The type of the object the method is read from.
        receiver: TypeId,
    },
    /// Any other value with a call signature: an arrow, a function expression or a parameter.
    Closure,
    /// A value of one of several function types, or a method that objects of several types have, each with its own
    /// signature.
    Union {
        /// The type of a function with the one signature the call passes its arguments through.
        signature: TypeId,
    },
    /// The overload, by its index among the callee's signatures, that the arguments fit.
    Overload(usize),
}

/// One instantiation of a generic function or class at a call or a `new`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instantiation {
    /// The generic symbol.
    pub generic: SymbolId,
    /// Its type arguments.
    pub arguments: Vec<TypeId>,
    /// The file of the call.
    pub file: usize,
    /// The span of the call.
    pub span: Span,
    /// Whether the type arguments are written at the call, rather than inferred.
    pub explicit: bool,
    /// The names of the generic's type parameters, in order.
    pub parameters: Vec<String>,
}

/// What a class declares itself, beside what it inherits.
#[derive(Clone, Debug, Default)]
pub struct OwnMembers {
    /// The names of its instance members.
    pub instance: Vec<String>,
    /// The names of its static members.
    pub statics: Vec<String>,
    /// Whether it has a constructor.
    pub constructor: bool,
}

/// A class of the program.
#[derive(Clone, Debug)]
pub struct ClassIr {
    /// Its name.
    pub name: String,
    /// The type of its instances.
    pub instance: TypeId,
    /// The type of the class value.
    pub value: TypeId,
    /// Its base class, by index in [`Program::classes`].
    pub base: Option<usize>,
    /// What its `extends` clause gives each type parameter of the base class, in order.
    pub base_arguments: Vec<TypeId>,
    /// What it declares itself.
    pub own: OwnMembers,
    /// The signature `new` calls, which gives an instance.
    pub construct: Signature,
    /// Its construct signatures when it has overloads, and `construct` is then the one of its implementation.
    pub overloads: Vec<Signature>,
    /// Its static members, those it inherits included.
    pub statics: Vec<Property>,
    /// The index of its module's file.
    pub file: usize,
    /// The span of its name at the declaration, or of the class when it has none.
    pub decl: Span,
    /// The name of the library's global it is (`Map`), for one that a class of the program extends: it has no
    /// declaration in [`Program::modules`].
    pub library: Option<String>,
}

/// One module of the program.
#[derive(Debug)]
pub struct ModuleIr {
    /// The index of its file in the list given to [`crate::check`].
    pub file: usize,
    /// Its path, relative to the project's `src`.
    pub name: String,
    /// Its syntax tree.
    pub ast: Module,
    /// The files of the modules it imports or re-exports from.
    pub imports: Vec<usize>,
    /// The files that it imports without names, only for what they do, each with the place of the text that names it.
    pub run_imports: Vec<(Span, usize)>,
    /// The files that it loads with `import()`, each with the place of the text that names it. They are not in `imports`.
    pub loads: Vec<(Span, usize)>,
    /// The files that run before it, in their order: those of `imports` without the ones that it imports only for their
    /// types, nor those that the code of the compiler reads.
    pub runs_after: Vec<usize>,
    /// The files of the language that the code of the compiler reads in it, which run before it too.
    pub(crate) read: BTreeSet<usize>,
    /// Its exported names, each with the type of its value, or the type it names.
    pub exports: Vec<(String, TypeId)>,
    /// The exported names that are a value and also a type (a class, or a constant and an alias with one name), each
    /// with that type.
    pub exported_types: Vec<(String, TypeId)>,
    /// The exported names that have a value, each with its symbol.
    pub export_symbols: Vec<(String, SymbolId)>,
}

impl ModuleIr {
    /// The files that it leads to, whenever they run.
    pub(crate) fn leads(&self) -> impl Iterator<Item = usize> {
        self.imports.iter().copied().chain(self.loads.iter().map(|(_, file)| *file))
    }

    /// Keeps `files` in the program, whose values the module reads although no import names them: they came to it from code
    /// that ran before, so they do not change the order.
    pub(crate) fn keeps(&mut self, files: impl IntoIterator<Item = usize>) {
        for file in files {
            if file != self.file && !self.imports.contains(&file) {
                self.imports.push(file);
            }
        }
    }

    /// Makes `files`, which are of the language, run before the module, since the code that the compiler wrote in it reads
    /// them.
    pub(crate) fn needs(&mut self, files: impl IntoIterator<Item = usize>) {
        let file = self.file;
        let files: Vec<usize> = files.into_iter().filter(|other| *other != file).collect();
        self.keeps(files.iter().copied());
        self.read.extend(files);
    }

    /// The files that run before it. The modules of the language import each other in circles, which are entered by the
    /// first of their files.
    fn before(&self) -> Vec<usize> {
        let all = self.runs_after.iter().chain(&self.read).copied();
        if is_of_language(self) { all.collect::<BTreeSet<_>>().into_iter().collect() } else { all.collect() }
    }
}

fn is_of_language(module: &ModuleIr) -> bool {
    crate::lang::is_core(&module.name) || module.name == ERRORS_NAME
}

/// The key of an expression node: its file, its span and its kind, since a node and its only child may share a span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct NodeKey {
    file: usize,
    span: Span,
    kind: Discriminant<Expr>,
}

/// What an expression takes from the type `any` of the library to another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnyTaken {
    /// It is an `any`, given where this type is asked for.
    Value(TypeId),
    /// It is a function given where one that takes `any` is: the places of those parameters, and the type of each.
    Parameters(Vec<(usize, TypeId)>),
}

/// The types of a read of a place that the code before it left with other types than its declaration gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Narrowed {
    /// The one of the declaration.
    pub declared: TypeId,
    /// The one that the read has.
    pub narrowed: TypeId,
    /// Whether what takes the value takes any that the declaration lets the place have.
    pub passes: bool,
}

/// What a value of type `from` loses where a `to` is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lost {
    pub kind: LostKind,
    pub from: TypeId,
    pub to: TypeId,
}

/// What no other type can say of a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LostKind {
    /// It has an `any` inside, where the other type has another one.
    Any,
    /// It is a tuple, or has one, where the other type has an array that can be written.
    Tuple,
    /// It is a class or a function, or has one, where the other type has an object with properties.
    Callable,
}

/// What the checker records while it checks.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tables {
    expr_types: HashMap<NodeKey, TypeId>,
    any_taken: HashMap<NodeKey, AnyTaken>,
    /// The reads of narrowed places, by their span: a chain and its last member have the same one.
    narrowed_reads: HashMap<(usize, Span), Narrowed>,
    /// The names of the variables and of the properties that get the value of one of those reads as it is.
    pub(crate) given_as_is: HashSet<String>,
    /// Where a value goes to a type that does not hold what it is.
    lost: HashMap<(usize, Span), Lost>,
    references: HashMap<(usize, Span), SymbolId>,
    /// The names as keys of the constants that hold a symbol of their own.
    unique_keys: HashMap<SymbolId, String>,
    calls: HashMap<(usize, Span), Callee>,
    array_patterns: HashMap<(usize, Span), TypeId>,
    /// The function expressions whose `this` has the type that the function type expected there declares.
    pub contextual_this: HashSet<(usize, Span)>,
    /// The calls of `comptime` whose result is a copy of the constant.
    pub copied_results: HashSet<(usize, Span)>,
    /// The tests `"name" in globalThis` of a name that the global scope has.
    pub global_tests: HashSet<(usize, Span)>,
    /// The functions that are values with an object of their properties, by the sequence of the two.
    pub function_objects: HashSet<(usize, Span)>,
    /// The `Record` and the mapped types written with keys that name no property: `string`, `number` or a template.
    pub open_records: HashSet<(usize, Span)>,
    instantiations: Vec<Instantiation>,
    type_arguments: HashMap<(usize, Span), TypeArguments>,
    /// The calls of a member of a value that may be one of several arrays, with the type of the elements of each.
    receivers: HashMap<(usize, Span), Vec<TypeId>>,
    /// The calls of a member of a value that may be of the library or any other object, with what each kind runs.
    kinds: HashMap<(usize, Span), Vec<KindCall>>,
    /// Whether one of them, or a write of `length`, may be of an array seen as an object.
    has_called_lists: bool,
    /// Whether a list that began empty is read somewhere as one of fewer types than it holds in the end.
    pub(crate) has_narrow_lists: bool,
    contexts: HashMap<(usize, Span), TypeId>,
    /// The types of the functions with a body that have overloads, by the span of the function.
    implementations: HashMap<(usize, Span), TypeId>,
    /// The types of the `async` and generator methods of object literals, by the span of the function.
    coroutines: HashMap<(usize, Span), TypeId>,
    /// The files with a generator.
    generators: HashSet<usize>,
    /// What a `yield*` or a `for await` goes over, by the span of its expression.
    delegations: HashMap<(usize, Span), Delegation>,
    /// What the declarations being checked before their turn have replaced, oldest first.
    replaced: Vec<Replaced>,
    /// How many of those declarations are open.
    out_of_turn: usize,
}

/// An entry of [`Tables`] before a declaration checked out of its turn replaced it.
#[derive(Clone, Debug)]
enum Replaced {
    Expression(NodeKey, TypeId),
    AnyTaken(NodeKey, AnyTaken),
    NarrowedRead((usize, Span), Narrowed),
    Lost((usize, Span), Lost),
    Reference((usize, Span), SymbolId),
    Call((usize, Span), Callee),
    ArrayPattern((usize, Span), TypeId),
    TypeArguments((usize, Span), TypeArguments),
    Context((usize, Span), TypeId),
    Implementation((usize, Span), TypeId),
    Coroutine((usize, Span), TypeId),
}

/// The type arguments of a call or a `new` of generic code, written or inferred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeArguments {
    /// The names of the type parameters, in order.
    pub parameters: Vec<String>,
    /// The type each one takes.
    pub arguments: Vec<TypeId>,
}

impl Tables {
    /// Notes that some array may be changed or called through an object type.
    pub(crate) fn note_called_lists(&mut self) {
        self.has_called_lists = true;
    }

    /// Records the type of `expr` in `file`; a node checked again keeps the type of its last check.
    pub fn expression(&mut self, file: usize, expr: &Expr, ty: TypeId) {
        let key = NodeKey { file, span: expr.span(), kind: std::mem::discriminant(expr) };
        let before = self.expr_types.insert(key, ty);
        self.keep(before.map(|ty| Replaced::Expression(key, ty)));
    }

    /// Records what `expr` in `file` takes from `any` to another type, or that it takes nothing: the last check of a
    /// node counts.
    pub fn any_taken(&mut self, file: usize, expr: &Expr, taken: Option<AnyTaken>) {
        let key = NodeKey { file, span: expr.span(), kind: std::mem::discriminant(expr) };
        let before = match taken {
            Some(taken) => self.any_taken.insert(key, taken),
            None => self.any_taken.remove(&key),
        };
        self.keep(before.map(|taken| Replaced::AnyTaken(key, taken)));
    }

    /// Records the types of the read at `span` in `file` when its place is narrowed there, or that it is not.
    pub(crate) fn narrowed_read(&mut self, file: usize, span: Span, read: Option<Narrowed>) {
        let key = (file, span);
        let before = match read {
            Some(read) => self.narrowed_reads.insert(key, read),
            None => self.narrowed_reads.remove(&key),
        };
        self.keep(before.map(|read| Replaced::NarrowedRead(key, read)));
    }

    /// The types of the read at `span` in `file`, when its place is narrowed there.
    pub(crate) fn narrowed_at(&self, file: usize, span: Span) -> Option<Narrowed> {
        self.narrowed_reads.get(&(file, span)).copied()
    }

    /// Records what is lost at `span` in `file`, or that nothing is.
    pub(crate) fn lost(&mut self, file: usize, span: Span, lost: Option<Lost>) {
        let key = (file, span);
        let before = match lost {
            Some(lost) => self.lost.insert(key, lost),
            None => self.lost.remove(&key),
        };
        self.keep(before.map(|lost| Replaced::Lost(key, lost)));
    }

    /// What is lost at `span` in `file`.
    pub(crate) fn lost_at(&self, file: usize, span: Span) -> Option<Lost> {
        self.lost.get(&(file, span)).copied()
    }

    /// Records the symbol a name reference in `file` resolves to.
    pub fn reference(&mut self, file: usize, ident: &Ident, symbol: SymbolId) {
        let key = (file, ident.span);
        let before = self.references.insert(key, symbol);
        self.keep(before.map(|symbol| Replaced::Reference(key, symbol)));
    }

    /// The symbol that the name at `span` in `file` resolves to.
    pub(crate) fn reference_at(&self, file: usize, span: Span) -> Option<SymbolId> {
        self.references.get(&(file, span)).copied()
    }

    /// Records the name as a key of the symbol that the constant `symbol` holds.
    pub(crate) fn record_unique_key(&mut self, symbol: SymbolId, key: String) {
        self.unique_keys.insert(symbol, key);
    }

    /// The name as a key of the symbol that the constant `symbol` holds.
    pub(crate) fn unique_key(&self, symbol: SymbolId) -> Option<&str> {
        self.unique_keys.get(&symbol).map(String::as_str)
    }

    /// Records the callee of the call at `span` in `file`.
    pub fn call(&mut self, file: usize, span: Span, callee: Callee) {
        let before = self.calls.insert((file, span), callee);
        self.keep(before.map(|callee| Replaced::Call((file, span), callee)));
    }

    /// The overload that the call at `span` in `file` calls, if it is one of several.
    pub fn overload_at(&self, file: usize, span: Span) -> Option<usize> {
        match self.calls.get(&(file, span))? {
            Callee::Overload(index) => Some(*index),
            _ => None,
        }
    }

    /// Records the type of what the array pattern at `span` in `file` takes apart.
    pub fn array_pattern(&mut self, file: usize, span: Span, ty: TypeId) {
        let before = self.array_patterns.insert((file, span), ty);
        self.keep(before.map(|ty| Replaced::ArrayPattern((file, span), ty)));
    }

    /// Records an instantiation.
    pub fn instantiation(&mut self, instantiation: Instantiation) {
        self.instantiations.push(instantiation);
    }

    /// The type arguments that the call at `span` of `file` has.
    pub fn arguments_at(&self, file: usize, span: Span) -> Option<&TypeArguments> {
        self.type_arguments.get(&(file, span))
    }

    /// Records the type arguments of the call or the `new` at `span` in `file`.
    pub fn type_arguments(&mut self, file: usize, span: Span, arguments: TypeArguments) {
        let before = self.type_arguments.insert((file, span), arguments);
        self.keep(before.map(|arguments| Replaced::TypeArguments((file, span), arguments)));
    }

    /// Records the generator at `span` in `file`, with the types of its values, of its result and of what `next` takes.
    pub fn generator(&mut self, file: usize, span: Span, arguments: Vec<TypeId>) {
        self.generators.insert(file);
        self.type_arguments(file, span, TypeArguments { parameters: Vec::new(), arguments });
    }

    /// Records what the `yield*` or the `for await` over the expression at `span` in `file` goes over.
    pub fn delegation(&mut self, file: usize, span: Span, delegation: Delegation) {
        self.delegations.insert((file, span), delegation);
    }

    /// The type arguments recorded for the call or the `new` at `span` in `file`.
    pub fn type_arguments_of(&self, file: usize, span: Span) -> Option<&TypeArguments> {
        self.type_arguments.get(&(file, span))
    }

    /// Records the type that the object literal at `span` in `file` is given to, or that the object pattern there
    /// takes apart.
    pub fn context(&mut self, file: usize, span: Span, ty: TypeId) {
        let before = self.contexts.insert((file, span), ty);
        self.keep(before.map(|ty| Replaced::Context((file, span), ty)));
    }

    /// Records the type that the function at `span` in `file`, the implementation of overloads, has by itself.
    pub fn implementation(&mut self, file: usize, span: Span, ty: TypeId) {
        let before = self.implementations.insert((file, span), ty);
        self.keep(before.map(|ty| Replaced::Implementation((file, span), ty)));
    }

    /// Records the type that the function at `span` in `file`, an `async` or generator method of an object literal, has
    /// by itself.
    pub fn coroutine(&mut self, file: usize, span: Span, ty: TypeId) {
        let before = self.coroutines.insert((file, span), ty);
        self.keep(before.map(|ty| Replaced::Coroutine((file, span), ty)));
    }

    /// Whether the function at `span` in `file` is the implementation of overloads.
    pub fn is_implementation(&self, file: usize, span: Span) -> bool {
        self.implementations.contains_key(&(file, span))
    }

    fn keep(&mut self, replaced: Option<Replaced>) {
        if self.out_of_turn > 0 {
            self.replaced.extend(replaced);
        }
    }

    /// Begins to check a declaration before its turn. The result goes to [`Self::end_out_of_turn`].
    pub fn begin_out_of_turn(&mut self) -> (usize, usize) {
        self.out_of_turn += 1;
        (self.replaced.len(), self.instantiations.len())
    }

    /// Ends it: what it replaced is again as it was, since that code may have been checked in its turn, and the
    /// instantiations it made are forgotten, since they are made again.
    pub fn end_out_of_turn(&mut self, (replaced, instantiations): (usize, usize)) {
        self.out_of_turn -= 1;
        self.instantiations.truncate(instantiations);
        for entry in self.replaced.split_off(replaced).into_iter().rev() {
            match entry {
                Replaced::Expression(key, ty) => {
                    self.expr_types.insert(key, ty);
                }
                Replaced::AnyTaken(key, taken) => {
                    self.any_taken.insert(key, taken);
                }
                Replaced::NarrowedRead(key, read) => {
                    self.narrowed_reads.insert(key, read);
                }
                Replaced::Lost(key, lost) => {
                    self.lost.insert(key, lost);
                }
                Replaced::Reference(key, symbol) => {
                    self.references.insert(key, symbol);
                }
                Replaced::Call(key, callee) => {
                    self.calls.insert(key, callee);
                }
                Replaced::ArrayPattern(key, ty) => {
                    self.array_patterns.insert(key, ty);
                }
                Replaced::TypeArguments(key, arguments) => {
                    self.type_arguments.insert(key, arguments);
                }
                Replaced::Context(key, ty) => {
                    self.contexts.insert(key, ty);
                }
                Replaced::Implementation(key, ty) => {
                    self.implementations.insert(key, ty);
                }
                Replaced::Coroutine(key, ty) => {
                    self.coroutines.insert(key, ty);
                }
            }
        }
    }

    /// Gives each type recorded what `f` makes of it.
    pub fn map_types(&mut self, f: &mut impl FnMut(TypeId) -> TypeId) {
        let of_expressions = self.expr_types.values_mut().chain(self.contexts.values_mut());
        let of_functions = self.array_patterns.values_mut().chain(self.implementations.values_mut());
        let of_functions = of_functions.chain(self.coroutines.values_mut());
        of_expressions.chain(of_functions).for_each(|ty| *ty = f(*ty));
        let instantiated = self.instantiations.iter_mut().flat_map(|i| &mut i.arguments);
        let given = self.type_arguments.values_mut().flat_map(|given| &mut given.arguments);
        let receivers = self.receivers.values_mut().flatten();
        instantiated.chain(given).chain(receivers).for_each(|ty| *ty = f(*ty));
        for taken in self.any_taken.values_mut() {
            match taken {
                AnyTaken::Value(ty) => *ty = f(*ty),
                AnyTaken::Parameters(asked) => asked.iter_mut().for_each(|(_, ty)| *ty = f(*ty)),
            }
        }
        for read in self.narrowed_reads.values_mut() {
            *read = Narrowed { declared: f(read.declared), narrowed: f(read.narrowed), ..*read };
        }
        for of in self.delegations.values_mut() {
            of.arguments.iter_mut().chain(&mut of.iterator).for_each(|ty| *ty = f(*ty));
        }
        for call in self.kinds.values_mut().flatten() {
            call.arguments.iter_mut().chain([&mut call.receiver]).for_each(|ty| *ty = f(*ty));
        }
    }

    /// The instantiations recorded.
    pub fn take_instantiations(&mut self) -> Vec<Instantiation> {
        std::mem::take(&mut self.instantiations)
    }

    /// The type recorded for `expr` in `file`.
    pub fn type_of(&self, file: usize, expr: &Expr) -> Option<TypeId> {
        let key = NodeKey { file, span: expr.span(), kind: std::mem::discriminant(expr) };
        self.expr_types.get(&key).copied()
    }
}

/// Where the modules of the crates and of the C libraries of a project are.
const CRATES: [&str; 2] = [".rt/types/crate/", ".rt/types/c/"];

/// A checked program.
#[derive(Debug)]
pub struct Program {
    /// The modules that parsed, dependencies before the modules that import them.
    pub modules: Vec<ModuleIr>,
    /// The modules of the toolchain that nothing leads to. [`Checked::link`](crate::Checked::link) uses those of the
    /// members that the program calls.
    unused: Vec<ModuleIr>,
    /// The files that a server runs.
    running: BTreeSet<usize>,
    /// The order in which the module graph says that the files run, without those that the checker adds.
    given: Option<Vec<usize>>,
    /// The symbols.
    pub symbols: Vec<SymbolInfo>,
    /// The types.
    pub types: Interner,
    /// The instantiations of generic code, each with its type arguments.
    pub instantiations: Vec<Instantiation>,
    /// The classes.
    pub classes: Vec<ClassIr>,
    /// The library's type of the texts of a tagged template, when the program names it or has one.
    pub template_texts: Option<TypeId>,
    /// The enums.
    pub enums: Vec<EnumIr>,
    /// The properties that the program gives to its functions.
    pub(crate) function_properties: Vec<crate::function_properties::FunctionProperty>,
    /// The calls that take the place of each element of JSX, by its file and its place.
    pub(crate) elements: HashMap<(usize, Span), Expr>,
    /// The interfaces of the library that `std/lang/` has a class for, by their name.
    pub(crate) library_generics: HashMap<String, u32>,
    /// The functions that make promises of the objects with a `then`, in a program that has one.
    pub thenables: Option<Thenables>,
    /// The functions that make the objects of generators, in a program that has one.
    pub generators: Option<Generators>,
    /// The file of `src/main.ts`, in a program whose default export the server calls. Its module may have another name
    /// by then: the one that people read.
    pub application: Option<usize>,
    /// Whether the program has no application, and its code starts servers.
    pub serves_in_code: bool,
    /// The text of the router, in a program with route files.
    pub router: Option<String>,
    /// The modules that were written with decorators, by their file: the rest of the program is of these texts.
    pub rewritten: std::collections::BTreeMap<usize, crate::decorated::Rewritten>,
    /// Why the program still has its decorators, when it has.
    pub refused: Option<String>,
    /// The server functions, in a program that serves some or may serve them.
    pub functions: Option<ServerFunctions>,
    /// What the `*.server.ts` files export that the browser can call. It is apart from `functions`, which says that the
    /// program answers the requests to them: a test, or a file that is checked alone, has no application, and its islands
    /// call them all the same.
    pub callable: Callable,
    tables: Tables,
}

/// The server functions of a program.
#[derive(Clone, Debug, Default)]
pub struct ServerFunctions {
    /// The text of [`FUNCTIONS`](crate::FUNCTIONS), the module that gives them to the server.
    pub text: String,
    /// Each one, in the order of the files and of their names.
    pub all: Vec<ServerFunction>,
    /// The forms of the types with parts of their inputs and outputs, which they name by their place.
    pub forms: Vec<WireForm>,
}

/// The server functions that the browser can call.
#[derive(Clone, Debug, Default)]
pub struct Callable {
    /// Each one, in the order of the files and of their names.
    pub all: Vec<ServerFunction>,
    /// The forms of the types with parts of their inputs and outputs, which they name by their place.
    pub forms: Vec<WireForm>,
}

/// What a `*.server.ts` file exports that `query`, `action` or `stream` of `rt:http` made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerFunction {
    /// The index of the file in the program.
    pub file: usize,
    /// The name of the export.
    pub export: String,
    /// Its name in the URL.
    pub name: String,
    /// What made it.
    pub kind: FunctionKind,
    /// The type of its input.
    pub input: TypeId,
    /// The type of its output, or of each value of a stream.
    pub output: TypeId,
    /// How its input goes through the network.
    pub input_form: WireForm,
    /// How its output does.
    pub output_form: WireForm,
}

/// The kinds of server functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionKind {
    /// It reads.
    Query,
    /// It changes something.
    Action,
    /// It gives values one after the other.
    Stream,
    /// It changes something with the fields of a form.
    Form,
}

impl FunctionKind {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Query, Self::Action, Self::Stream, Self::Form];

    /// Its name in `rt:http`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Action => "action",
            Self::Stream => "stream",
            Self::Form => "formAction",
        }
    }

    /// The class of `std/http/fn/` of its objects.
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Query => "Query",
            Self::Action => "Action",
            Self::Stream => "Stream",
            Self::Form => "FormAction",
        }
    }
}

impl Program {
    /// The program with the names that the modules of `other`, the same program, have by now.
    pub(crate) fn named_as(mut self: Box<Self>, other: &Self) -> Self {
        for module in &mut self.modules {
            if let Some(same) = other.modules.iter().find(|one| one.file == module.file) {
                module.name.clone_from(&same.name);
            }
        }
        *self
    }

    /// Whether the `Record` or the mapped type at `span` in `file` has keys that name no property.
    pub(crate) fn is_open_record(&self, file: usize, span: Span) -> bool {
        self.tables.open_records.contains(&(file, span))
    }

    pub(crate) fn new(
        modules: Vec<ModuleIr>,
        symbols: Vec<SymbolInfo>,
        types: Interner,
        instantiations: Vec<Instantiation>,
        classes: Vec<ClassIr>,
        tables: Tables,
        given: Option<Vec<usize>>,
    ) -> Self {
        let mut out = Self {
            modules: Vec::new(),
            unused: Vec::new(),
            running: BTreeSet::new(),
            given,
            symbols,
            types,
            instantiations,
            classes,
            template_texts: None,
            enums: Vec::new(),
            function_properties: Vec::new(),
            elements: HashMap::new(),
            library_generics: HashMap::new(),
            functions: None,
            callable: Callable::default(),
            thenables: None,
            generators: None,
            router: None,
            rewritten: std::collections::BTreeMap::new(),
            refused: None,
            application: None,
            serves_in_code: false,
            tables,
        };
        out.put_in_order(modules);
        out
    }

    /// Whether a server runs the module of `file`. It runs none that only imports of types and calls of `import()`
    /// lead to.
    #[must_use]
    pub fn runs(&self, file: usize) -> bool {
        self.running.contains(&file)
    }

    /// Puts the modules in the order in which they run: that of the graph, where each module comes after those of the
    /// language that its code reads, and then the one of the application. The ones that no server runs go at the end.
    fn put_in_order(&mut self, mut modules: Vec<ModuleIr>) {
        modules.sort_by_key(|m| m.file);
        let of_file: HashMap<usize, &ModuleIr> = modules.iter().map(|m| (m.file, m)).collect();
        let before = |file: usize| -> Vec<usize> {
            let all = of_file.get(&file).map(|m| m.before()).unwrap_or_default();
            all.into_iter().filter(|file| of_file.contains_key(file)).collect()
        };
        let mut order = Order::default();
        if let Some(given) = &self.given {
            let of_graph: HashSet<usize> = given.iter().copied().collect();
            for &file in given.iter().filter(|file| of_file.contains_key(file)) {
                // What it imports is there, or runs after it in a circle.
                let read = &of_file[&file].read;
                let is_added = |other: &usize| read.contains(other) || !of_graph.contains(other);
                before(file).into_iter().filter(is_added).for_each(|other| order.add(other, &before));
                order.add(file, &|_| Vec::new());
            }
            for module in modules.iter().filter(|m| m.name == APPLICATION) {
                order.add(module.file, &before);
            }
        } else {
            for file in entries(&modules) {
                order.add(file, &before);
            }
        }
        for module in modules.iter().filter(|m| is_of_language(m)) {
            order.add(module.file, &before);
        }
        self.running = order.modules().iter().copied().collect();
        for module in &modules {
            order.add(module.file, &before);
        }
        let places: HashMap<usize, usize> = order.modules().iter().enumerate().map(|(at, file)| (*file, at)).collect();
        modules.sort_by_key(|m| places[&m.file]);
        self.modules = modules;
    }

    /// Gives the program these modules, without those of the toolchain that no other one leads to.
    pub(crate) fn set_modules(&mut self, modules: Vec<ModuleIr>) {
        let mut reached: Vec<usize> = Vec::new();
        let mut next: Vec<usize> = modules
            .iter()
            .filter(|m| !crate::lang::is_core(&m.name) && m.name != ERRORS_NAME)
            .map(|m| m.file)
            .collect();
        while let Some(file) = next.pop() {
            if !reached.contains(&file) {
                reached.push(file);
                next.extend(modules.iter().filter(|m| m.file == file).flat_map(ModuleIr::leads));
            }
        }
        let (used, unused) = modules.into_iter().partition(|m| reached.contains(&m.file));
        self.unused = unused;
        self.put_in_order(used);
    }

    /// Takes every module out, those that nothing leads to included.
    pub(crate) fn take_modules(&mut self) -> Vec<ModuleIr> {
        self.join_unused();
        std::mem::take(&mut self.modules)
    }

    /// Puts the modules that nothing leads to with the others.
    pub(crate) fn join_unused(&mut self) {
        self.modules.append(&mut self.unused);
    }

    /// `ty`, or the array of strings that the texts of a tagged template are.
    pub fn stored_texts(&mut self, ty: TypeId) -> TypeId {
        if self.template_texts != Some(ty) {
            return ty;
        }
        self.types.intern(Type::Array { element: well_known::STRING, readonly: true })
    }

    /// The symbol `symbol` stands for, with its imports followed.
    #[must_use]
    pub fn target_of(&self, mut symbol: SymbolId) -> SymbolId {
        while let Some(target) = self.symbols[symbol].target {
            symbol = target;
        }
        symbol
    }

    /// Makes the call at `span` of `file` a call of the function `symbol`, of type `ty`, by the name `name`, with these
    /// type parameters and type arguments.
    pub(crate) fn set_call(
        &mut self,
        (file, span): (usize, Span),
        name: &Ident,
        (symbol, ty): (SymbolId, TypeId),
        (parameters, arguments): (Vec<String>, Vec<TypeId>),
    ) {
        self.tables.expression(file, &Expr::Ident(name.clone()), ty);
        self.tables.reference(file, name, symbol);
        self.tables.call(file, span, Callee::Function(symbol));
        let of_call = TypeArguments { parameters: parameters.clone(), arguments: arguments.clone() };
        self.tables.type_arguments(file, span, of_call);
        let made = Instantiation { generic: symbol, arguments, file, span, explicit: false, parameters };
        self.instantiations.push(made);
    }

    /// Gives `expr`, which takes the place of another one in the module of `file`, its type.
    pub(crate) fn set_type(&mut self, file: usize, expr: &Expr, ty: TypeId) {
        self.tables.expression(file, expr, ty);
    }

    /// Makes `name`, which takes the place of another expression in the module of `file`, a use of the function
    /// `symbol`, of type `ty`.
    pub(crate) fn set_reference(&mut self, file: usize, name: &Ident, (symbol, ty): (SymbolId, TypeId)) {
        self.tables.expression(file, &Expr::Ident(name.clone()), ty);
        self.tables.reference(file, name, symbol);
    }

    /// Notes that the sequence at `span` in the module of `file` is a function with the object of its properties.
    pub(crate) fn set_function_object(&mut self, file: usize, span: Span) {
        self.tables.function_objects.insert((file, span));
    }

    /// Whether the sequence at `span` in the module of `file` is a function, its last part, with the object of its
    /// properties, the first one.
    #[must_use]
    pub fn is_function_object(&self, file: usize, span: Span) -> bool {
        self.tables.function_objects.contains(&(file, span))
    }

    /// Whether the module of `file` has a generator.
    pub(crate) fn has_generators(&self, file: usize) -> bool {
        self.tables.generators.contains(&file)
    }

    /// What the `yield*` or the `for await` over the expression at `span` in the module of `file` goes over, once.
    pub(crate) fn take_delegation(&mut self, file: usize, span: Span) -> Option<Delegation> {
        self.tables.delegations.remove(&(file, span))
    }

    /// Gives the generic function that `name` reads as a value in the module of `file` its type arguments.
    pub(crate) fn set_value_arguments(&mut self, file: usize, name: &Ident, arguments: Vec<TypeId>) {
        self.tables.type_arguments(file, name.span, TypeArguments { parameters: Vec::new(), arguments });
    }

    /// Notes that the first argument of the call at `span` in the module of `file` is one of several arrays, whose
    /// elements have the types `elements`.
    pub(crate) fn set_receivers(&mut self, file: usize, span: Span, elements: Vec<TypeId>) {
        if elements.len() > 1 {
            self.tables.receivers.insert((file, span), elements);
        }
    }

    /// Notes that some call may be of a member of an array through an object type.
    pub(crate) fn note_called_lists(&mut self) {
        self.tables.note_called_lists();
    }

    /// Whether some call of a member, or some write of `length`, may be of an array through an object type.
    #[must_use]
    pub fn has_called_lists(&self) -> bool {
        self.tables.has_called_lists
    }

    /// Records what the call at `span` in the module of `file` runs for each kind of receiver of the library.
    pub(crate) fn set_kinds(&mut self, file: usize, span: Span, calls: Vec<KindCall>) {
        if !calls.is_empty() {
            self.tables.kinds.insert((file, span), calls);
        }
    }

    /// Gives the call at `span` of the module of `file` its type arguments, which take the place of those it has.
    pub(crate) fn set_arguments(&mut self, file: usize, span: Span, arguments: Vec<TypeId>) {
        self.tables.type_arguments(file, span, TypeArguments { parameters: Vec::new(), arguments });
    }

    /// The type of `expr`, an expression of the module of `file`, after narrowing at that use.
    #[must_use]
    pub fn type_of(&self, file: usize, expr: &Expr) -> Option<TypeId> {
        self.tables.type_of(file, expr)
    }

    /// Each place where a value goes to a type that does not hold what it is, in the order of the files and of the
    /// places: the file, the span and what is lost.
    pub(crate) fn lost(&self) -> Vec<(usize, Span, Lost)> {
        let lost = self.tables.lost.iter().map(|((file, span), lost)| (*file, *span, *lost));
        let mut lost: Vec<_> = lost.collect();
        lost.sort_unstable_by_key(|(file, span, ..)| (*file, span.lo, span.hi));
        lost
    }

    /// What `expr`, an expression of the module of `file`, takes from the type `any` to another one.
    #[must_use]
    pub fn any_taken_at(&self, file: usize, expr: &Expr) -> Option<&AnyTaken> {
        let key = NodeKey { file, span: expr.span(), kind: std::mem::discriminant(expr) };
        self.tables.any_taken.get(&key)
    }

    /// The types of the read at `span` in the module of `file`, when what is before it narrowed the place it reads.
    #[must_use]
    pub fn narrowed_at(&self, file: usize, span: Span) -> Option<Narrowed> {
        self.tables.narrowed_at(file, span)
    }

    /// Whether some variable or property `name` gets the value of the read of a narrowed place as it is, so that it may
    /// not be of the type that the assignment leaves the variable or the property with.
    #[must_use]
    pub fn is_given_as_is(&self, name: &str) -> bool {
        self.tables.given_as_is.contains(name)
    }

    /// Every read of a narrowed place: its file, its span and its types.
    pub fn narrowed_reads(&self) -> impl Iterator<Item = (usize, Span, Narrowed)> + '_ {
        self.tables.narrowed_reads.iter().map(|((file, span), read)| (*file, *span, *read))
    }

    /// Whether the function expression at `span` in the module of `file` takes the type of its `this` from the function
    /// type expected there.
    #[must_use]
    pub fn has_contextual_this(&self, file: usize, span: Span) -> bool {
        self.tables.contextual_this.contains(&(file, span))
    }

    /// Whether the global scope has the name that the test `"name" in globalThis` at `span` asks for.
    pub(crate) fn has_global(&self, file: usize, span: Span) -> bool {
        self.tables.global_tests.contains(&(file, span))
    }

    /// Whether the result of the call of `comptime` at `span` in the module of `file` is a copy of the constant, which
    /// the program may write; one that is not is the constant itself.
    #[must_use]
    pub fn is_copied_result(&self, file: usize, span: Span) -> bool {
        self.tables.copied_results.contains(&(file, span))
    }

    /// The type of what the array pattern at `span` in the module of `file` takes apart.
    #[must_use]
    pub fn array_pattern_at(&self, file: usize, span: Span) -> Option<TypeId> {
        self.tables.array_patterns.get(&(file, span)).copied()
    }

    /// The symbol the name reference `ident` of the module of `file` resolves to.
    #[must_use]
    pub fn symbol_of(&self, file: usize, ident: &Ident) -> Option<SymbolId> {
        self.tables.references.get(&(file, ident.span)).copied()
    }

    /// The name as a key of the symbol that `ident`, a name reference of the module of `file`, holds: `[KEY]` for a
    /// constant `KEY` with a `Symbol()` of its own.
    #[must_use]
    pub fn unique_key(&self, file: usize, ident: &Ident) -> Option<&str> {
        self.tables.unique_key(self.target_of(self.symbol_of(file, ident)?))
    }

    /// Whether `name` is the name of a member that a symbol is the key of.
    #[must_use]
    pub fn is_symbol_key(&self, name: &str) -> bool {
        name.starts_with("[Symbol.") || self.tables.unique_keys.values().any(|key| key == name)
    }

    /// The callee `call`, a call of the module of `file`, resolves to.
    #[must_use]
    pub fn callee_of(&self, file: usize, call: &CallExpr) -> Option<Callee> {
        self.tables.calls.get(&(file, call.span)).copied()
    }

    /// The type that the function at `span` of the module of `file` has by itself, when it implements overloads: its name
    /// has the type of those.
    #[must_use]
    pub fn implementation_at(&self, file: usize, span: Span) -> Option<TypeId> {
        self.tables.implementations.get(&(file, span)).copied()
    }

    /// The type that the function at `span` of the module of `file`, an `async` or generator method of an object
    /// literal, has by itself: the type expected there may ask for no promise.
    #[must_use]
    pub fn coroutine_at(&self, file: usize, span: Span) -> Option<TypeId> {
        self.tables.coroutines.get(&(file, span)).copied()
    }

    /// Which signature of its callee, by its index, the call or the `new` at `span` in the module of `file` goes through,
    /// when there are several.
    #[must_use]
    pub fn overload_at(&self, file: usize, span: Span) -> Option<usize> {
        self.tables.overload_at(file, span)
    }

    /// The type of a function with the one signature that the call at `span` passes its arguments through, when what it
    /// calls is of several function types.
    #[must_use]
    pub fn union_signature(&self, file: usize, span: Span) -> Option<TypeId> {
        match self.tables.calls.get(&(file, span)) {
            Some(Callee::Union { signature }) => Some(*signature),
            _ => None,
        }
    }

    /// The type arguments of the call or the `new` at `span` in the module of `file`, methods included.
    #[must_use]
    pub fn type_arguments_at(&self, file: usize, span: Span) -> Option<&TypeArguments> {
        self.tables.type_arguments.get(&(file, span))
    }

    /// The types of the elements of the arrays that the first argument of the call at `span` in the module of `file` may
    /// be, when they are several. The call is one of the function with each of them as its first type argument.
    #[must_use]
    pub fn receivers_at(&self, file: usize, span: Span) -> &[TypeId] {
        self.tables.receivers.get(&(file, span)).map_or(&[], Vec::as_slice)
    }

    /// What the call at `span` of a member in the module of `file` runs when its receiver is a value of the library, for
    /// each kind of them that it may be. Any other receiver is an object with a method.
    #[must_use]
    pub fn kinds_at(&self, file: usize, span: Span) -> &[KindCall] {
        self.tables.kinds.get(&(file, span)).map_or(&[], Vec::as_slice)
    }

    /// The type that the object literal at `span` of the module of `file` is given to, or that the object pattern there
    /// takes apart: the one that declares the properties their keys name. None for a literal that nothing expects.
    #[must_use]
    pub fn context_of(&self, file: usize, span: Span) -> Option<TypeId> {
        self.tables.contexts.get(&(file, span)).copied()
    }

    /// The class whose instances have type `instance`.
    #[must_use]
    pub fn class_of_instance(&self, instance: TypeId) -> Option<usize> {
        self.classes.iter().position(|c| c.instance == instance)
    }

    /// The interface of the library that `std/lang/` has a class for and that `ty` is, by its name, with its type
    /// arguments. Linking makes it that class, so this is for the program as it was written.
    #[must_use]
    pub fn library_interface(&self, ty: TypeId) -> Option<(&str, Vec<TypeId>)> {
        self.library_interface_in(&self.types, ty)
    }

    /// The same for a type of `types`, which holds the types of the program and the ones that an analysis made.
    #[must_use]
    pub fn library_interface_in(&self, types: &Interner, ty: TypeId) -> Option<(&str, Vec<TypeId>)> {
        types.interface_among(&self.library_generics, ty)
    }

    /// Whether the instances of class `class` are instances of class `ancestor`: the same class or a subclass.
    #[must_use]
    pub fn derives(&self, class: usize, ancestor: usize) -> bool {
        let mut current = Some(class);
        while let Some(c) = current {
            if c == ancestor {
                return true;
            }
            current = self.classes[c].base;
        }
        false
    }

    /// Whether a list that began empty is read somewhere as one of fewer types than it holds in the end, so that the read
    /// of one of its elements may throw.
    #[must_use]
    pub fn has_narrow_lists(&self) -> bool {
        self.tables.has_narrow_lists
    }

    /// The instantiation made at the call of `file` at `span`, if any.
    #[must_use]
    pub fn instantiation_at(&self, file: usize, span: Span) -> Option<&Instantiation> {
        self.instantiations.iter().find(|i| i.file == file && i.span == span)
    }

    /// The module of `file`, if it parsed.
    #[must_use]
    pub fn module(&self, file: usize) -> Option<&ModuleIr> {
        self.modules.iter().find(|m| m.file == file)
    }

    /// Whether `file` is a module of the toolchain whose functions without a body are the runtime's: that of the error
    /// classes, one of the language core or the `native.ts` of a module of the standard library or of a
    /// crate.
    #[must_use]
    pub fn declares_natives(&self, file: usize) -> bool {
        let is_native = |m: &ModuleIr| {
            ["rt:"].iter().chain(&CRATES).any(|root| m.name.starts_with(root)) && m.name.ends_with("/native.ts")
        };
        self.declares_errors(file) || self.is_core(file) || self.module(file).is_some_and(is_native)
    }

    /// Whether `file` is a module of the language core.
    #[must_use]
    pub fn is_core(&self, file: usize) -> bool {
        self.module(file).is_some_and(|m| crate::lang::is_core(&m.name))
    }

    /// Whether `file` is the module of the error classes.
    #[must_use]
    pub fn declares_errors(&self, file: usize) -> bool {
        self.module(file).is_some_and(|m| m.name == ERRORS_NAME)
    }
}

/// Where a program without a module graph starts: the files that no other one names, and the first one of each circle that
/// nothing else leads to.
fn entries(modules: &[ModuleIr]) -> Vec<usize> {
    let leads: HashMap<usize, Vec<usize>> = modules.iter().map(|m| (m.file, m.leads().collect())).collect();
    let next = |file: usize| leads.get(&file).cloned().unwrap_or_default();
    let named: BTreeSet<usize> = leads.values().flatten().copied().collect();
    let (first, others): (Vec<usize>, Vec<usize>) = modules.iter().map(|m| m.file).partition(|f| !named.contains(f));
    let mut found = Vec::new();
    let mut seen = Order::default();
    for file in first.into_iter().chain(others) {
        if !seen.modules().contains(&file) {
            found.push(file);
            seen.add(file, &next);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use rtc_swc::common::{BytePos, Span};

    use super::Tables;
    use crate::intern::well_known;

    #[test]
    fn a_context_keeps_the_last_type_and_gets_back_the_one_before_code_checked_out_of_its_turn() {
        let span = Span { lo: BytePos(1), hi: BytePos(9) };
        let mut tables = Tables::default();
        tables.context(0, span, well_known::STRING);
        tables.context(0, span, well_known::NUMBER);
        assert_eq!(tables.contexts.get(&(0, span)), Some(&well_known::NUMBER));
        let turn = tables.begin_out_of_turn();
        tables.context(0, span, well_known::BOOLEAN);
        assert_eq!(tables.contexts.get(&(0, span)), Some(&well_known::BOOLEAN));
        tables.end_out_of_turn(turn);
        assert_eq!(tables.contexts.get(&(0, span)), Some(&well_known::NUMBER));
    }
}
