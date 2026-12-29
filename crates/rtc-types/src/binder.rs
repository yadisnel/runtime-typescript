//! The binder and the state of a check (007 T004): the types, the relation cache, the scopes and symbols of the binder, the
//! diagnostics, and the resolution of type annotations.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{
    Expr, Lit, Pat, TsEntityName, TsFnOrConstructorType, TsFnParam, TsKeywordTypeKind, TsLit, TsType, TsTypeElement,
    TsTypeOperatorOp, TsUnionOrIntersectionType,
};
use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_syntax::parse::FIRST;

use crate::Diagnostic;
use crate::codes;
use crate::intern::{Interner, Parameter, Predicate, Property, Signature, Type, TypeId, well_known};
use crate::relate::Relations;

/// The name of the value of an export without one, which no program can write.
pub(crate) const UNNAMED: &str = "*default*";

/// What a name binds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SymbolKind {
    /// A `let` binding.
    Let,
    /// A `const` binding.
    Const,
    /// A function declaration.
    Function,
    /// A parameter.
    Parameter,
    /// A class declaration, whose members come with classes (T013).
    Class,
    /// A name imported with `import type`: a type only, never read as a value (TS1361).
    TypeImport,
    /// A name imported that its module exports with `export type`: a type only, never read as a value (TS1362).
    TypeExport,
    /// An enum that is not `const`: its object exists from its declaration on (TS2450 before).
    Enum,
}

/// Whether the type a generic stands for is being settled, which settles the ones inside it only once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Settling {
    #[default]
    Idle,
    Running,
}

/// What declarations being checked give the names they declare.
#[derive(Clone, Debug, Default)]
pub(crate) struct DeclaredState {
    /// The scope of the declarations of each file of the library, once a program names one of them (`library.rs`).
    pub library: [Option<Scope>; crate::library::FILES],
    /// While the types of a list of declarations are built, the type arguments that do not fit a constraint yet, with
    /// it and the place: a type that names itself in its heritage has no members until it is built.
    pub unfit_arguments: Option<Vec<(TypeId, TypeId, Span)>>,
    /// The type parameters of generic functions given to the call being read that the function it returns takes
    /// (`generic_values.rs`).
    pub composed: Vec<u32>,
    /// The type parameters of the call being read whose type a parameter of a function given to it took already.
    pub fixed: Vec<(u32, TypeId)>,
    /// The type parameters of the call being read that only a mapped type has told of.
    pub told_by_mapped: Vec<u32>,
    /// The types the last generic signature gave its type parameters.
    pub last_inferred: Vec<(u32, TypeId)>,
    /// The type parameters that are the type of a key (`hashable.rs`).
    pub key_params: HashSet<u32>,
    /// The module of the declarations of the environment, when the program has them (`environment.rs`).
    pub environment: Option<usize>,
    /// The `let`s without a type or a value, and what types them.
    pub auto_lets: AutoLets,
    /// The enum whose initializers are being checked: its name, its members and the one initialized.
    pub enum_init: Option<crate::enums::EnumInit>,
    /// The enums declared more than once in a list, whose declarations make one enum.
    pub enum_merges: crate::enum_merges::EnumMerges,
    /// The interfaces declared more than once in a list, whose declarations make one type.
    pub interface_merges: crate::merging::InterfaceMerges,
    /// For each entry of `this_types`, the symbol a condition narrows `this.a.b` through, once one needs it.
    pub this_symbols: Vec<Option<usize>>,
    /// The `const`s whose value can stand for a condition where they are tested, with that value.
    pub aliases: HashMap<usize, Expr>,
    /// How many aliases the condition being read has followed.
    pub alias_depth: usize,
    /// The `const`s whose value may be a constant enum expression, with that value.
    pub const_values: HashMap<usize, Expr>,
    /// What each operand that may not run assigns, by where it is.
    pub operand_assignments: HashMap<crate::operand_assignments::OperandPlace, Vec<usize>>,
    /// The variables that an operand assigns, with the type each one has where the operand does not run.
    pub skipped_operands: HashMap<crate::operand_assignments::OperandPlace, Vec<crate::flow::Fact>>,
    /// The official number the next error has in place of its own: that of two types too large to compare.
    pub next_official: Option<u32>,
    /// The objects that `const`s hold as constants.
    pub const_objects: HashMap<usize, Expr>,
    /// The names as keys of the `const`s that hold a `Symbol()` of their own, by the file and the place where each is
    /// declared.
    pub unique_keys: HashMap<(usize, BytePos), String>,
    /// The key names the `const`s of the scope being hoisted give, before their symbols are declared: its classes
    /// are built first. A name in a constant object is there by its path, `a.b`.
    pub pending_keys: HashMap<String, String>,
    /// The initializers of the `const`s of the list being hoisted that may be constant enum expressions, by name.
    pub pending_consts: HashMap<String, Expr>,
    /// Whether the type a generic stands for is being settled.
    pub settling: Settling,
    /// How many type literals the type being resolved is inside.
    pub type_literal_depth: usize,
    /// The names the imports of the program bind.
    pub imported: Vec<crate::imports::ImportedName>,
    /// The `let`s, parameters and `catch` bindings their scope assigns again after their declaration.
    pub reassigned: HashSet<usize>,
    /// The names destructured together from one value of a union type.
    pub groups: Vec<crate::aliases::DestructuredGroup>,
    /// The values `export * as name from "m"` exports, with the module `m` whose object each is.
    pub namespace_exports: HashMap<usize, usize>,
    /// The type a getter without an annotation is checked to return: its setter's annotated parameter type.
    pub getter_return: Option<(TypeId, Span)>,
    /// Whether the next function checked is called where it is written.
    pub immediate: bool,
    /// The type of the receiver of the generic call being checked, when its function declares one.
    pub call_receiver: Option<TypeId>,
    /// What becomes of the literals the function about to be checked returns.
    pub result_literals: ResultLiterals,
    /// Whether the target of the assignment being checked is also read (`x += 1`).
    pub compound_target: bool,
    /// What the conditions around tell of the elements of the value that the next array pattern destructures, by the
    /// part of their path.
    pub narrowed_parts: HashMap<String, TypeId>,
    /// Whether a computed name of a class member is being checked: `this` and `super` there are TS2465 and TS2466.
    pub in_computed_name: bool,
    /// The classes of a base cycle already reported (TS2506), with the file where it was first met.
    pub cyclic_classes: HashMap<u32, usize>,
    /// The `let` and `const` names read before their declaration (TS2448).
    pub early_reads: HashSet<usize>,
    /// The place whose value the object pattern about to be bound takes apart.
    pub pattern_place: Option<crate::flow::Place>,
    /// The variables that hold the `true` or `false` last written in them.
    pub fresh_booleans: HashSet<usize>,
    /// The variables without an annotation whose initializer is being checked.
    pub initializing: Vec<usize>,
    /// What the context expects of the class expression being checked.
    pub class_context: Option<TypeId>,
    /// The elements put so far in each array that began empty and without a type.
    pub evolving: HashMap<usize, Vec<TypeId>>,
    /// The module of the error classes, in a program that names one.
    pub errors: Option<usize>,
    /// Where the first statement of the module being checked starts.
    pub module_start: BytePos,
    /// The arrays the body of each loop being checked adds elements to, innermost last.
    pub growing_in_loops: Vec<Vec<usize>>,
    /// Where the read of an array that the expression around it only grows or measures starts.
    pub growing_read: Option<BytePos>,
    /// The declarations a module exports where they are declared, by file and where their name starts.
    pub exported_names: HashSet<(usize, BytePos)>,
    /// The values exported with `export type * as name from`: types only to an importer.
    pub type_only_exports: HashSet<usize>,
    /// The object types mapped types gave.
    pub mapped_objects: HashSet<TypeId>,
    /// The conditional and the mapped types that wait for a type parameter.
    pub places: crate::waiting_places::Places,
    /// The classes with a member whose computed name is not one known name: what its instances have is not all known.
    pub open_classes: HashSet<u32>,
    /// Those of them whose instances have a member named by a constant or a property that holds some text.
    pub text_named: HashSet<u32>,
    /// The classes the globals of the library make as bases, by name.
    pub library_bases: HashMap<String, u32>,
    /// The classes whose `extends` clause gives their base other type arguments than it takes.
    pub unfit_bases: HashSet<u32>,
    /// How many templates of mapped types are being read for their errors.
    pub open_templates: usize,
    /// The pairs of target and source inference has read in the call being resolved.
    pub inferred_pairs: HashSet<(TypeId, TypeId)>,
    /// How many object types inference is inside of.
    pub inference_depth: usize,
    /// What inference into the `infer` of a conditional type has found so far.
    pub found: crate::conditional_types::Found,
    /// The union an object literal is checked against by its one object type: the context of its functions.
    pub union_context: Option<TypeId>,
    /// The type parameter that stands for `this` in each class and interface, by its generic.
    pub this_params: HashMap<u32, u32>,
    /// The classes and the interfaces whose members name their `this` type, by the type the program reads.
    pub open_types: HashMap<TypeId, crate::this_types::OpenType>,
    /// The classes with members, their own or inherited, whose type their bodies gave.
    pub inferred_classes: HashSet<u32>,
    /// The intersections of types whose members name their `this` type, by their members.
    pub open_intersections: HashMap<Vec<TypeId>, TypeId>,
    /// The `this` type of the class or the interface being read or checked.
    pub this_type: Option<TypeId>,
    /// What each method without a return type was found to return, by its file and place.
    pub inferred_returns: HashMap<(usize, Span), TypeId>,
    /// The predicate the body of a method gives it, by the same place.
    pub inferred_predicates: HashMap<(usize, Span), Predicate>,
    /// The type assignments gave each field declared without one, by its file and the place of its name.
    pub inferred_fields: HashMap<(usize, Span), TypeId>,
    /// The assignments to the fields of `this` in the constructor or the static block being checked.
    pub field_writes: Option<crate::field_types::FieldWrites>,
    /// The properties assigned to each function of a scope (`f.name = value`).
    pub expandos: HashMap<usize, Vec<Property>>,
    /// Those of each function whose values have not been checked, which tell their types.
    pub late_expandos: HashMap<usize, Vec<crate::expando::LateProperty>>,
    /// The first statement of the scope that assigns each of them, by the function and the name.
    pub expando_assignments: HashMap<(usize, String), Span>,
    /// The whole of each parameter property of the constructors checked, by its file and where its name starts.
    pub parameter_properties: HashMap<(usize, BytePos), Span>,
    /// The values a module's own `export type { name }` lists, by module and exported name.
    pub type_only_names: HashSet<(usize, String)>,
    /// The interfaces that share their name, and so their instances, with a class.
    pub class_interfaces: HashMap<u32, Vec<rtc_swc::ast::TsInterfaceDecl>>,
    /// The errors of the text of the modules: by module, start and official number.
    pub parse_errors: HashSet<(usize, u32, u32)>,
    /// The imports and listed exports that come back to themselves, by module and where they start.
    pub circular_aliases: HashSet<(usize, BytePos)>,
    /// The constraints of type parameters that need their own parameter, which count as none.
    pub circular_constraints: HashSet<(usize, BytePos)>,
    /// The types the bodies of a class's members without a return type give them, by the class, whether they
    /// are static, and the member's name.
    pub inferred_members: HashMap<(u32, bool, String), TypeId>,
    /// The `const`s without an annotation, whose literal widens where another name takes it.
    pub widening_consts: HashSet<usize>,
    /// The `switch`es without a `default` whose clauses take every value, by their file and their place.
    pub exhaustive: HashSet<(usize, BytePos)>,
    /// The module each namespace of `import * as` holds the types of.
    pub namespace_modules: HashMap<usize, usize>,
    /// Where each `let`, parameter and `catch` binding its scope assigns is assigned last.
    pub last_assigned: HashMap<usize, BytePos>,
    /// For each block being checked, innermost last, where each name it assigns is assigned last.
    pub block_assignments: Vec<HashMap<String, BytePos>>,
    /// The variables whose declaration has not been reached (`late.rs`).
    pub late: HashMap<usize, crate::late::LateVariable>,
    /// The bodies whose type may be asked for before the checker reaches them (`late_returns.rs`).
    pub late_returns: crate::late_returns::LateReturns,
    /// For each instance field whose value is being checked, the scope its value would have as a function.
    pub field_scopes: Vec<usize>,
    /// The functions whose parameters are being bound, innermost last.
    pub later_parameters: Vec<crate::later_parameters::LaterParameters>,
    /// The symbols of the parameters read before they are bound, by file and place.
    pub reserved_parameters: HashMap<(usize, Span), usize>,
    /// The fields and the classes around what is being checked.
    pub members: MembersAround,
    /// How many times a type has read with `typeof` a name that was not declared yet.
    pub early_queries: usize,
    /// The reads inside a function of a `let` declared outside it and unassigned at that point: the symbol, the
    /// file and the name's span. Each is `type::unassigned` if nothing in the program ever assigns the name.
    pub deferred_reads: Vec<(usize, usize, Span)>,
    /// The symbols that a declaration checked before its turn assigns, while one is.
    pub late_marks: Option<Vec<usize>>,
    /// The symbols declared by checking a declaration before its turn, which declares them again.
    pub late_symbols: Vec<std::ops::Range<usize>>,
    /// The types of the bodies that give functions which call them again.
    pub recursive_returns: crate::recursive_returns::RecursiveReturns,
    /// The type parameters that another type stands for in what is being read, a mapped type's key among them.
    pub substituted: Vec<String>,
    /// The types of the object and array literals among the arguments of the call being read.
    pub literals_given: HashSet<TypeId>,
    /// The aliases without type parameters that name themselves inside another type, by file and place.
    pub recursive_aliases: HashSet<(usize, BytePos)>,
    /// The scopes open where that declaration is written: what is declared inside it is read in its order.
    pub late_depth: usize,
    /// The symbols that the modules of the cycle being hoisted declare, which every round declares again.
    pub cycle_symbols: Option<crate::module_cycles::CycleSymbols>,
}

/// The `let`s without a type or a value: one its body never assigns is `undefined`; one it assigns holds what the
/// assignments before a read left (TS7005 and TS7034 where that cannot be followed).
#[derive(Clone, Debug, Default)]
pub(crate) struct AutoLets {
    /// The names each body being checked assigns anywhere, innermost last.
    pub assigned_names: Vec<Vec<String>>,
    /// Each such `let`, with whether its body assigns it.
    pub typed: HashMap<usize, bool>,
    /// Those already reported at their declaration (TS7034).
    pub reported: HashSet<usize>,
}

/// What `this` is where it is read: a method's, a class's or an annotated `this` parameter's type, or nothing a
/// plain `function` declares (`strict::free-this`, the official TS2683, when read).
#[derive(Clone, Copy, Debug)]
pub(crate) enum ThisContext {
    Typed(TypeId),
    Implicit,
}

/// A value binding.
#[derive(Clone, Debug)]
pub(crate) struct Symbol {
    /// The declared or inferred type.
    pub ty: TypeId,
    /// What it binds.
    pub kind: SymbolKind,
    /// The span of its name at the declaration.
    pub decl: Span,
    /// Whether it is definitely assigned at the point being checked.
    pub assigned: bool,
    /// Whether its declaration was reached (`let` and `const` are in their temporal dead zone before).
    pub reached: bool,
    /// Whether a duplicate declaration was reported at its name.
    pub duplicate_reported: bool,
    /// The symbol an import binds this name to, whose type it reads.
    pub alias: Option<usize>,
    /// Its name.
    pub name: String,
    /// The index of its module's file.
    pub file: usize,
    /// How many scopes are open where it is declared: 1 at the top level of its module.
    pub depth: usize,
}

/// One scope: its value names and its type names.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope {
    values: HashMap<String, usize>,
    types: HashMap<String, TypeId>,
    /// The type parameters of each generic type name, and the generic's index in the interner.
    generics: HashMap<String, (Vec<u32>, u32)>,
    /// The namespaces declared in the scope, by name, with their index in the table of namespaces.
    namespaces: HashMap<String, usize>,
    /// The aliases read again at each use, with their type parameters and body: those built with type operators.
    deferred: HashMap<String, DeferredAlias>,
}

impl Scope {
    /// The types declared in the scope.
    pub(crate) fn declared_types(&self) -> impl Iterator<Item = TypeId> + '_ {
        self.types.values().copied()
    }

    /// The names of the types the scope declares, in no order.
    pub fn type_names(&self) -> Vec<&str> {
        self.types.keys().map(String::as_str).collect()
    }
    /// Whether it declares the type `name`, and none of the outer scopes' counts.
    pub(crate) fn declares_type(&self, name: &str) -> bool {
        self.types.contains_key(name)
    }

    /// The type parameters of the type `name` the scope declares, when it has them or is read again at each use.
    pub fn generic(&self, name: &str) -> Option<Generic> {
        let deferred = self.deferred.get(name).cloned().map(Generic::Deferred);
        deferred.or_else(|| self.generics.get(name).cloned().map(|(params, id)| Generic::Instance(params, id)))
    }
}

/// An alias read again at each use: its type parameters, its body and the module whose names the body reads.
#[derive(Clone, Debug)]
pub(crate) struct DeferredAlias {
    pub params: Option<rtc_swc::ast::TsTypeParamDecl>,
    pub body: TsType,
    pub module: usize,
    pub name: String,
}

/// How a generic type takes its type arguments.
#[derive(Clone, Debug)]
pub(crate) enum Generic {
    /// By its type parameters and its index in the interner.
    Instance(Vec<u32>, u32),
    /// By reading its body again.
    Deferred(DeferredAlias),
}

impl Scope {
    /// The type declared under `name`.
    pub fn type_of(&self, name: &str) -> Option<TypeId> {
        self.types.get(name).copied()
    }

    /// The type parameters and the interner's index of the generic type declared under `name`.
    pub fn generic_of(&self, name: &str) -> Option<(Vec<u32>, u32)> {
        self.generics.get(name).cloned()
    }

    /// The symbol of the value declared under `name`.
    pub fn value_of(&self, name: &str) -> Option<usize> {
        self.values.get(name).copied()
    }
}

/// What becomes of the literals a function without an annotation returns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ResultLiterals {
    /// They stay where the context expects them.
    #[default]
    AsExpected,
    /// They widen whatever the context expects.
    Widened,
}

/// The fields and the classes around what is being checked.
#[derive(Clone, Debug, Default)]
pub(crate) struct MembersAround {
    /// For each class around the point being checked that is written in the value of a field, the class around it and the
    /// fields of that one without a value yet.
    pub fields_around: Vec<(String, Vec<String>)>,
    /// The values of fields being checked, static ones too: the depth of the scopes around each, and how many frames of
    /// narrowed types were open there.
    pub field_frames: Vec<(usize, usize)>,
    /// How many functions were open around the value of a field or the constructor's parameters being checked: what is
    /// read there with no function in between is read while the object is built.
    pub building: Option<usize>,
    /// The abstract properties and accessors of each class; its abstract methods are not here.
    pub abstract_properties: HashSet<(u32, String)>,
    /// Whether the class being checked is an expression.
    pub in_class_value: bool,
    /// Whether the next function checked is a method or an accessor of a literal or of a class expression.
    pub of_value: bool,
}

/// When the body of a function runs, for what the code around it knows of a name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BodyRuns {
    /// Where it is written: the function is called there.
    Here,
    /// Later, and it is a value, an arrow or a method of a literal: what the code around knows of a name that nothing
    /// assigns after it holds in it.
    AsValue,
    /// Later, and it is a declaration.
    #[default]
    Later,
}

/// What the function being checked returns.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReturnContext {
    /// The annotation, if the function has one.
    pub declared: Option<TypeId>,
    /// What the context expects each value it returns to be, without an annotation.
    pub expected: Option<TypeId>,
    /// What the context expects each value a generator yields to be, without an annotation.
    pub expected_yield: Option<TypeId>,
    /// What the context says a caller sends to a generator, without an annotation: the value of its `yield`.
    pub expected_sent: Option<TypeId>,
    /// The types of its `return` expressions, for an inferred return type.
    pub returned: Vec<TypeId>,
    /// The depth of the function's own scope: a name declared at a lower depth is read later, when it is called.
    pub scope: usize,
    /// Whether the function is `async`, a generator, or both.
    pub kind: crate::lib_types::FunctionKind,
    /// The types of its `yield` expressions, for an inferred generator type.
    pub yielded: Vec<TypeId>,
    /// What the place of each of its `yield` expressions expects the value sent there to be.
    pub asked: Vec<TypeId>,
    /// When its body runs.
    pub runs: BodyRuns,
    /// What becomes of the literals it returns.
    pub literals: ResultLiterals,
    /// Where its body starts: a name assigned after it holds no narrowing inside it.
    pub start: BytePos,
    /// Whether a `return` statement of its own was met: a function expression without one whose end is never
    /// reached returns `never`.
    pub has_return: bool,
    /// Whether what is being checked is a value the function returns, which its type depends on.
    pub returning: bool,
    /// How many frames of narrowed types were open where the function is written.
    pub frames: usize,
    /// For a constructor, the instance type a value it returns must fit (TS2409).
    pub instance: Option<TypeId>,
    /// The symbol of each parameter with a name of its own, by position.
    pub parameters: Vec<Option<usize>>,
    /// What its only returned value tells of a parameter, when it writes no return type.
    pub refined: Option<Predicate>,
}

/// The checker of one program.
#[derive(Clone)]
pub(crate) struct Checker {
    /// The interned types.
    pub types: Interner,
    /// The relation cache.
    pub relations: Relations,
    /// The type errors found so far.
    pub diagnostics: Vec<Diagnostic>,
    /// The index of the file being checked.
    pub file: usize,
    /// The scopes, innermost last.
    pub scopes: Vec<Scope>,
    /// Every symbol of the file.
    pub symbols: Vec<Symbol>,
    /// The functions being checked, innermost last.
    pub returns: Vec<ReturnContext>,
    /// The frames of narrowed types, innermost last (`flow.rs`).
    pub narrowing: Vec<HashMap<usize, TypeId>>,
    /// What `this` is in the functions and methods being checked, innermost last.
    pub this_types: Vec<ThisContext>,
    /// The function symbols declared with overload signatures: their type is the overloads', not the body's.
    pub overloaded: HashSet<usize>,
    /// The modules of the program (`modules.rs`).
    pub modules: Vec<crate::modules::ModuleInfo>,
    /// The module each import leads to.
    pub links: crate::links::Links,
    /// The property reads a condition narrowed (`a.b.c`), by their root's symbol and the path after it: each is
    /// a symbol of its own, so its narrowing lives in the frames as a name's does.
    pub path_symbols: HashMap<(usize, String), usize>,
    /// What declarations being checked give the names they declare.
    pub declared: DeclaredState,
    pub ever_assigned: HashSet<usize>,
    /// What the typed IR records (`ir.rs`).
    pub ir: crate::ir::Tables,
    /// The imports bound before their module was hoisted, by file and span.
    pub early_imports: HashSet<(usize, Span)>,
    /// Whether the module being checked is a declaration file, where declarations need no body.
    pub ambient: bool,
    /// The namespaces of the program (`namespaces.rs`).
    pub namespaces: crate::namespaces::Namespaces,
    /// The generics of the library whose arguments `await`, generators and `for…of` read, by name (`lib_types.rs`).
    pub library_generics: HashMap<String, u32>,
    /// The kind of the next function to check, set by the caller that knows its declaration.
    pub function_kind: crate::lib_types::FunctionKind,
    /// The index of each enum by the span of its name.
    pub enum_ids: HashMap<(usize, Span), u32>,
    /// Each enum, for the typed IR.
    pub enum_irs: HashMap<u32, crate::enum_objects::EnumIr>,
    /// The object of each enum, its value.
    pub enum_objects: HashMap<u32, TypeId>,
    /// The objects of the numeric enums, which read a member's name by its value.
    pub numeric_enum_objects: HashSet<TypeId>,
    /// The names of the `const` enums, by the span of their declaration: their objects have no members of
    /// `Object.prototype`.
    pub const_enum_names: HashSet<(usize, Span)>,
    /// The interner's index of each generic type by the span of its name.
    pub generic_ids: HashMap<(usize, Span), u32>,
    /// Whether the types of a list of declarations are being built.
    pub building_types: bool,
    /// The type parameters of the deferred aliases being read, innermost last.
    pub deferred_params: Vec<Vec<String>>,
    /// How many deferred aliases are being read, one inside another.
    pub deferred_depth: usize,
    /// The deferred aliases read so far, by module, where their body starts and arguments.
    pub deferred_reads_done: HashMap<(usize, BytePos, Vec<TypeId>), TypeId>,
    /// The type parameters of the class whose static member is being read: out of its reach.
    pub static_params: Vec<u32>,
    /// The type arguments of the last generic call instantiated.
    pub last_type_arguments: Vec<TypeId>,
    /// The names of the type parameters of the last generic call instantiated.
    pub last_type_parameters: Vec<String>,
    /// The type arguments written at the call being checked.
    pub call_type_args: Vec<TypeId>,
    /// Where the explicit type arguments of that call are written, from the first to the last.
    pub call_type_args_span: Option<Span>,
    /// Where each of those type arguments is written, for TS2344.
    pub call_type_arg_spans: Vec<Span>,
    /// The type the context expects of the call being checked, which infers a type parameter its arguments leave
    /// open.
    pub call_expected: Option<TypeId>,
    /// The type parameters of the program (`generics.rs`).
    pub type_params: Vec<crate::generics::TypeParamInfo>,
    /// The index of each type parameter by the span of its name.
    pub type_param_ids: HashMap<(usize, Span), u32>,
    /// The classes of the program (`classes.rs`).
    pub classes: Vec<crate::classes::ClassInfo>,
    /// The index of each class by the span of its name, or of the class when it has none.
    pub class_ids: HashMap<(usize, Span), u32>,
    /// The classes whose bodies enclose the point being checked, innermost last.
    pub class_stack: Vec<u32>,
    /// The class whose computed member name is being checked: there `super` is the enclosing class's.
    pub computed_name_of: Option<u32>,
    /// In the constructor of a derived class, whether `super()` has yet to be called.
    pub super_pending: bool,
    /// The classes whose constructors enclose the point being checked, innermost last.
    pub constructors: Vec<u32>,
    /// In a field initializer, the fields of its class that are not initialized yet: reading one through `this`
    /// is TS2729.
    pub uninitialized_fields: Vec<String>,
    /// For each loop, switch or labelled statement being checked, innermost last, its label (none for a loop or a
    /// switch) and the definite assignment at each `break` that leaves it.
    pub exits: crate::control_flow::Exits,
}

impl Checker {
    /// A checker for one file, with an empty module scope.
    pub fn new(file: usize) -> Self {
        Checker {
            types: Interner::default(),
            relations: Relations::default(),
            diagnostics: Vec::new(),
            file,
            scopes: vec![Scope::default()],
            symbols: Vec::new(),
            returns: Vec::new(),
            narrowing: vec![HashMap::new()],
            this_types: Vec::new(),
            overloaded: HashSet::new(),
            modules: Vec::new(),
            links: crate::links::Links::of_names(Vec::new()),
            exits: crate::control_flow::Exits::default(),
            ir: crate::ir::Tables::default(),
            type_params: Vec::new(),
            type_param_ids: HashMap::new(),
            call_type_args: Vec::new(),
            call_type_args_span: None,
            call_type_arg_spans: Vec::new(),
            call_expected: None,
            last_type_arguments: Vec::new(),
            static_params: Vec::new(),
            deferred_depth: 0,
            deferred_params: Vec::new(),
            generic_ids: HashMap::new(),
            enum_ids: HashMap::new(),
            library_generics: HashMap::new(),
            namespaces: Vec::new(),
            early_imports: HashSet::new(),
            ambient: false,
            function_kind: crate::lib_types::FunctionKind::default(),
            enum_irs: HashMap::new(),
            enum_objects: HashMap::new(),
            numeric_enum_objects: HashSet::new(),
            const_enum_names: HashSet::new(),
            building_types: false,
            deferred_reads_done: HashMap::new(),
            last_type_parameters: Vec::new(),
            classes: Vec::new(),
            class_ids: HashMap::new(),
            class_stack: Vec::new(),
            computed_name_of: None,
            super_pending: false,
            constructors: Vec::new(),
            uninitialized_fields: Vec::new(),
            ever_assigned: HashSet::new(),
            path_symbols: HashMap::new(),
            declared: DeclaredState::default(),
        }
    }

    /// Reports `code` over `span`.
    pub fn report(&mut self, code: &'static str, span: Span, message: String) {
        self.report_numbered(code, 0, span, message);
    }

    /// Reports an error whose code covers several official numbers, with the one the official compiler gives it
    /// (0 when the code's row says it).
    pub fn report_numbered(&mut self, code: &'static str, official: u32, span: Span, message: String) {
        self.report_labelled(code, official, span, (message, String::new()));
    }

    /// The same with the label of the span.
    pub fn report_labelled(
        &mut self,
        code: &'static str,
        official: u32,
        span: Span,
        (message, label): (String, String),
    ) {
        let next = self.declared.next_official.take().map(|official| (codes::for_official(official), official));
        let (code, official) = next.unwrap_or((code, official));
        self.diagnostics.push(Diagnostic {
            code,
            file: self.file,
            start: offset(span.lo),
            end: offset(span.hi),
            message,
            label,
            official,
        });
    }

    /// Reports an error by the number the official compiler gives it, with the code that lists the number;
    /// `type::other` when none does.
    pub fn report_official(&mut self, official: u32, span: Span, message: String) {
        self.report_numbered(codes::for_official(official), official, span, message);
    }

    /// Whether `source` is assignable to `target`.
    pub fn assignable(&mut self, source: TypeId, target: TypeId) -> bool {
        // A member without a type written fits as the type its body gives says.
        let source = self.with_late_members(source);
        if let Some(converts) = self.converts(source, target) {
            return converts;
        }
        self.relations.assignable(&mut self.types, source, target)
    }

    /// Gives a generic type its body; what was related with another body is found again.
    pub fn set_generic_body(&mut self, generic: u32, body: TypeId) {
        if self.types.generic_body(generic) != body {
            self.types.set_generic_body(generic, body);
            self.relations.forget();
        }
    }

    /// Opens a scope.
    pub fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    /// The types the innermost scope declares.
    pub fn scope_types(&self) -> HashMap<String, crate::namespaces::NamedType> {
        let Some(scope) = self.scopes.last() else { return HashMap::new() };
        let named = |(name, ty): (&String, &TypeId)| {
            let generic = scope.generic(name);
            let namespace = scope.namespaces.get(name).copied();
            (name.clone(), crate::namespaces::NamedType { ty: Some(*ty), generic, value: false, namespace })
        };
        scope.types.iter().map(named).collect()
    }

    /// Declares a namespace in the innermost scope.
    pub fn declare_namespace(&mut self, name: &str, index: usize) {
        self.scopes.last_mut().expect("a scope").namespaces.insert(name.to_owned(), index);
    }

    /// The namespace `name` resolves to, innermost scope first.
    pub fn lookup_namespace(&self, name: &str) -> Option<usize> {
        self.visible_scopes().find_map(|scope| scope.namespaces.get(name).copied())
    }

    /// Closes the innermost scope.
    pub fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// Declares a value in the innermost scope; a second declaration of a name in the same scope is
    /// `type::duplicate`, reported at both names (TS2451).
    pub fn declare(&mut self, name: &str, ty: TypeId, kind: SymbolKind, decl: Span) -> usize {
        let reached = matches!(kind, SymbolKind::Function | SymbolKind::Parameter);
        let assigned = reached;
        let (file, depth) = (self.file, self.scopes.len());
        if let Some(reserved) = self.declared.reserved_parameters.remove(&(file, decl)) {
            self.symbols[reserved].ty = ty;
            self.scopes.last_mut().expect("a scope").values.insert(name.to_owned(), reserved);
            return reserved;
        }
        let index = self.place_symbol(Symbol {
            ty,
            kind,
            decl,
            assigned,
            reached,
            duplicate_reported: false,
            alias: None,
            name: name.to_owned(),
            file,
            depth,
        });
        // The value of an unnamed export has no name to repeat.
        if name == UNNAMED {
            return index;
        }
        let previous = self.scopes.last().expect("a scope").values.get(name).copied();
        // A declaration of a name the module imports replaces the import, whose conflict is TS2440.
        if previous.is_some_and(|p| self.is_imported_symbol(p)) {
            self.scopes.last_mut().expect("a scope").values.insert(name.to_owned(), index);
            return index;
        }
        let scope = self.scopes.last_mut().expect("a scope");
        if let Some(previous) = scope.values.get(name).copied() {
            let (official, message) = if self.is_enum(previous) || self.is_enum(index) {
                (2567, crate::merging::ENUM_CLASH.to_owned())
            } else {
                (2451, format!("Cannot redeclare block-scoped variable '{name}'."))
            };
            if !self.symbols[previous].duplicate_reported {
                self.symbols[previous].duplicate_reported = true;
                let span = self.symbols[previous].decl;
                self.report_numbered(codes::DUPLICATE, official, span, message.clone());
            }
            self.symbols[index].duplicate_reported = true;
            self.report_numbered(codes::DUPLICATE, official, decl, message);
            return previous;
        }
        scope.values.insert(name.to_owned(), index);
        index
    }

    /// Whether a symbol is an enum, `const` or not.
    pub(crate) fn is_enum(&self, index: usize) -> bool {
        let symbol = &self.symbols[index];
        symbol.kind == SymbolKind::Enum || self.const_enum_names.contains(&(symbol.file, symbol.decl))
    }

    /// Marks `index` as assigned at this point, and assigned somewhere in the program.
    pub fn mark_assigned(&mut self, index: usize) {
        if let (false, Some(marks)) = (self.symbols[index].assigned, &mut self.declared.late_marks) {
            marks.push(index);
        }
        self.symbols[index].assigned = true;
        self.ever_assigned.insert(index);
    }

    /// Reports the deferred reads of names nothing in the program assigns (TS2454), as the official compiler does
    /// for a variable declared without an initializer and never assigned.
    pub fn report_deferred_reads(&mut self) {
        let reads = std::mem::take(&mut self.declared.deferred_reads);
        let file = self.file;
        for (index, read_file, span) in reads {
            if self.ever_assigned.contains(&index) {
                continue;
            }
            let message = format!("Variable '{}' is used before being assigned.", self.symbols[index].name);
            self.file = read_file;
            self.report(codes::UNASSIGNED, span, message);
        }
        self.file = file;
    }

    /// The symbol `name` resolves to, innermost scope first.
    pub fn lookup(&self, name: &str) -> Option<usize> {
        self.visible_scopes().find_map(|scope| scope.values.get(name).copied())
    }

    /// The symbol `name` resolves to in the innermost scope only.
    pub fn lookup_local(&self, name: &str) -> Option<usize> {
        self.scopes.last().and_then(|scope| scope.values.get(name).copied())
    }

    /// The value names in scope, sorted, for spelling suggestions.
    pub fn names_in_scope(&self) -> Vec<String> {
        let mut names: Vec<String> = self.visible_scopes().flat_map(|scope| scope.values.keys().cloned()).collect();
        names.sort_unstable();
        names
    }

    /// The type names every scope declares, sorted.
    pub fn type_names_in_scope(&self) -> Vec<String> {
        let mut names: Vec<String> = self.visible_scopes().flat_map(|scope| scope.types.keys().cloned()).collect();
        names.sort_unstable();
        names
    }

    /// Declares a type alias or an interface in the innermost scope.
    pub fn declare_type(&mut self, name: &str, ty: TypeId) {
        self.scopes.last_mut().expect("a scope").types.insert(name.to_owned(), ty);
    }

    /// Whether the innermost scope declares the type `name` as `ty`.
    pub(crate) fn declares_type(&self, name: &str, ty: TypeId) -> bool {
        self.scopes.last().is_some_and(|scope| scope.types.get(name) == Some(&ty))
    }

    /// Forgets the type `name` of the innermost scope.
    pub fn undeclare_type(&mut self, name: &str) {
        self.scopes.last_mut().expect("a scope").types.remove(name);
    }

    /// Runs `f` with the type parameters of `params` in scope.
    pub fn with_type_params<R>(
        &mut self,
        params: Option<&rtc_swc::ast::TsTypeParamDecl>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let Some(params) = params else { return f(self) };
        self.push_scope();
        self.declare_type_params(params);
        let result = f(self);
        self.pop_scope();
        result
    }

    /// Records the type parameters of the generic type `name` declared in the current scope.
    pub fn declare_generic(&mut self, name: &str, params: Vec<u32>, generic: u32) {
        self.scopes.last_mut().expect("a scope").generics.insert(name.to_owned(), (params, generic));
    }

    /// The interner's index of the generic type declared at `span`, added on first use.
    pub fn generic_id(&mut self, span: Span, name: &str, params: Vec<u32>) -> u32 {
        // A span is an offset within a file: two files may have declarations at the same one.
        if let Some(id) = self.generic_ids.get(&(self.file, span)) {
            return *id;
        }
        let id = self.types.new_generic(self.shown_name(name), params);
        self.generic_ids.insert((self.file, span), id);
        id
    }

    /// Records an alias to read again at each use.
    pub fn declare_deferred(&mut self, name: &str, params: Option<rtc_swc::ast::TsTypeParamDecl>, body: TsType) {
        let alias = DeferredAlias { params, body, module: self.file, name: name.to_owned() };
        self.scopes.last_mut().expect("a scope").deferred.insert(name.to_owned(), alias);
    }

    /// Declares in the innermost scope the type parameters of a type another module declares.
    pub fn declare_imported_generic(&mut self, name: &str, generic: Generic) {
        let scope = self.scopes.last_mut().expect("a scope");
        match generic {
            Generic::Instance(params, id) => {
                scope.generics.insert(name.to_owned(), (params, id));
            }
            Generic::Deferred(alias) => {
                scope.deferred.insert(name.to_owned(), alias);
            }
        }
    }

    /// The alias `name` reads again at each use, from the scope that declares it.
    fn lookup_deferred(&self, name: &str) -> Option<DeferredAlias> {
        let scope = self.visible_scopes().find(|scope| scope.types.contains_key(name))?;
        scope.deferred.get(name).cloned()
    }

    /// Whether `ty` names an alias of a mapped type with arguments that wait for a type parameter: an object, whatever
    /// its properties turn out to be.
    pub(crate) fn is_waiting_mapped(&mut self, ty: &TsType) -> bool {
        let TsType::TsTypeRef(reference) = ty else { return false };
        let TsEntityName::Ident(name) = &reference.type_name else { return false };
        if !self.lookup_deferred(&name.sym).is_some_and(|alias| matches!(alias.body, TsType::TsMappedType(_))) {
            return false;
        }
        let arguments: Vec<TypeId> =
            reference.type_params.iter().flat_map(|a| &a.params).map(|argument| self.resolve(argument)).collect();
        arguments.iter().any(|argument| self.types.mentions_param(*argument))
    }

    /// How the type `name` takes type arguments, from the scope that declares it.
    pub fn lookup_named_generic(&self, name: &str) -> Option<Generic> {
        self.visible_scopes().find(|scope| scope.types.contains_key(name))?.generic(name)
    }

    /// The type parameters of the type `name`, from the scope that declares it.
    pub fn lookup_generic(&self, name: &str) -> Option<(Vec<u32>, u32)> {
        let scope = self.visible_scopes().find(|scope| scope.types.contains_key(name))?;
        scope.generics.get(name).cloned()
    }

    /// The generic type `name` of the library, when the program declares no type of that name.
    pub fn undeclared_generic(&mut self, name: &str) -> Option<(Vec<u32>, u32)> {
        if self.lookup_type(name).is_some() { None } else { self.library_generic_type(name) }
    }

    /// The type alias or interface `name` resolves to.
    pub fn lookup_type_name(&self, name: &str) -> Option<TypeId> {
        self.lookup_type(name)
    }

    pub(crate) fn lookup_type(&self, name: &str) -> Option<TypeId> {
        self.visible_scopes().find_map(|scope| scope.types.get(name).copied())
    }

    /// The type an annotation denotes.
    pub fn resolve(&mut self, ty: &TsType) -> TypeId {
        match ty {
            // A function that returns `x is T` returns a `boolean`; one that asserts it returns nothing.
            TsType::TsTypePredicate(predicate) if predicate.asserts => well_known::VOID,
            TsType::TsTypePredicate(_) => well_known::BOOLEAN,
            TsType::TsKeywordType(keyword) => keyword_type(keyword.kind),
            TsType::TsTypeLit(literal) => self.type_literal(literal),
            TsType::TsArrayType(array) => {
                let element = self.resolve(&array.elem_type);
                self.types.intern(Type::Array { element, readonly: false })
            }
            TsType::TsTupleType(tuple) => self.tuple_type(tuple),
            TsType::TsTypeOperator(operator) if operator.op == TsTypeOperatorOp::ReadOnly => {
                let inner = self.resolve(&operator.type_ann);
                self.readonly(inner)
            }
            TsType::TsParenthesizedType(inner) => self.resolve(&inner.type_ann),
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsUnionType(union)) => {
                let members: Vec<TypeId> = union.types.iter().map(|t| self.resolve(t)).collect();
                self.types.union(&members)
            }
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsIntersectionType(intersection)) => {
                let members: Vec<TypeId> = intersection.types.iter().map(|t| self.resolve(t)).collect();
                self.intersection(&members)
            }
            TsType::TsFnOrConstructorType(TsFnOrConstructorType::TsFnType(function)) => self.function_type(function),
            TsType::TsFnOrConstructorType(TsFnOrConstructorType::TsConstructorType(constructor)) => {
                self.constructor_type(constructor)
            }
            // `infer U` is the type parameter its conditional type declared.
            TsType::TsInferType(infer) => {
                self.lookup_type_name(&infer.type_param.name.sym).unwrap_or(well_known::ERROR)
            }
            TsType::TsTypeRef(reference) => match &reference.type_name {
                TsEntityName::Ident(name) => self.type_reference(name, reference),
                TsEntityName::TsQualifiedName(qualified) => {
                    let named = self.qualified_type(&qualified.left, &qualified.right);
                    let name = qualified.right.sym.to_string();
                    let arguments: Vec<&TsType> =
                        reference.type_params.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
                    self.named_reference(&name, named, &arguments, reference.span)
                }
            },
            TsType::TsImportType(import) => self.import_type(import),
            _ => self.resolve_operator(ty),
        }
    }

    /// The literal types and the type operators.
    fn resolve_operator(&mut self, ty: &TsType) -> TypeId {
        match ty {
            TsType::TsLitType(literal) => match &literal.lit {
                TsLit::Number(n) => self.types.intern(Type::NumberLiteral(n.value.to_bits())),
                TsLit::Str(s) => self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned())),
                TsLit::Bool(b) => self.types.intern(Type::BooleanLiteral(b.value)),
                TsLit::Tpl(template) => self.template_type(template),
                TsLit::BigInt(_) => well_known::BIGINT,
            },
            // `unique symbol` is a `symbol` of its own; rt reads it as `symbol`.
            TsType::TsTypeOperator(operator) if operator.op == TsTypeOperatorOp::Unique => well_known::SYMBOL,
            TsType::TsTypeOperator(operator) if operator.op == TsTypeOperatorOp::KeyOf => {
                let inner = self.resolve(&operator.type_ann);
                self.keyof(inner)
            }
            TsType::TsTypeQuery(query) => self.type_query(query),
            TsType::TsIndexedAccessType(access) => self.indexed_access(access),
            TsType::TsMappedType(mapped) => self.mapped(mapped),
            TsType::TsConditionalType(conditional) => self.conditional_type(conditional),
            TsType::TsThisType(_) => self.declared.this_type.unwrap_or(well_known::ERROR),
            _ => well_known::ERROR,
        }
    }

    /// `Array<T>` and `ReadonlyArray<T>` of the library, when the program does not declare those names: TS2314
    /// without their one type argument.
    fn library_array(&mut self, name: &rtc_swc::ast::Ident, args: &[TypeId], at: Span) -> Option<TypeId> {
        // The library declares the members of both; a reference to one is the array in its declarations too.
        let declared = !crate::library::is_library_file(self.file) && self.lookup_type(&name.sym).is_some();
        if !(&*name.sym == "Array" || &*name.sym == "ReadonlyArray") || declared {
            return None;
        }
        let readonly = &*name.sym == "ReadonlyArray";
        let [element] = args else {
            let message = format!("Generic type '{}<T>' requires 1 type argument(s).", name.sym);
            self.report_official(2314, at, message);
            return Some(well_known::ERROR);
        };
        Some(self.types.intern(Type::Array { element: *element, readonly }))
    }

    /// A reference to a named type, with its type arguments: `Array<T>` and `ReadonlyArray<T>` of the library, or
    /// a generic type of the program instantiated by them.
    fn type_reference(&mut self, name: &rtc_swc::ast::Ident, reference: &rtc_swc::ast::TsTypeRef) -> TypeId {
        let arguments: Vec<&TsType> = reference.type_params.iter().flat_map(|a| &a.params).map(AsRef::as_ref).collect();
        let args: Vec<TypeId> = arguments.iter().map(|a| self.resolve(a)).collect();
        let spans: Vec<Span> = arguments.iter().map(Spanned::span).collect();
        if let Some(array) = self.library_array(name, &args, reference.span) {
            return array;
        }
        if self.is_utility(&name.sym) {
            return self.written_utility(&name.sym, &args, &spans, reference.span);
        }
        if let Some(generic) = self.library_generic(&name.sym) {
            // A generic of the library stays an instance: `await`, generators and `for…of` read its arguments.
            let params = self.types.generic_params(generic);
            let building = std::mem::replace(&mut self.building_types, true);
            let ty = self.instantiate_named(&name.sym, generic, &params, &args, &spans, reference.span);
            self.building_types = building;
            return ty;
        }
        if let Some(alias) = self.lookup_deferred(&name.sym) {
            return self.read_alias(&alias, &args, reference.span);
        }
        let body = self.named_type(name);
        if let Type::Param(param) = *self.types.get(body)
            && self.static_params.contains(&param)
        {
            let message = "Static members cannot reference class type parameters.".to_owned();
            self.report_official(2302, name.span, message);
            return well_known::ERROR;
        }
        let own = self.lookup_generic(&name.sym);
        let library = own.is_none();
        match own.or_else(|| self.undeclared_generic(&name.sym)) {
            Some((params, generic)) if !params.is_empty() || (args.is_empty() && !library) => {
                self.instantiate_named(&name.sym, generic, &params, &args, &spans, reference.span)
            }
            _ => {
                if !args.is_empty() && body != well_known::ERROR {
                    let message = format!("Type '{}' is not generic.", name.sym);
                    self.report_official(2315, reference.span, message);
                }
                body
            }
        }
    }

    /// A generic type of another module with its type arguments.
    pub(crate) fn instantiate_generic(
        &mut self,
        name: &str,
        generic: &Generic,
        args: &[TypeId],
        spans: &[Span],
        at: Span,
    ) -> TypeId {
        match generic {
            Generic::Instance(params, id) => self.instantiate_named(name, *id, params, args, spans, at),
            Generic::Deferred(alias) => self.read_alias(alias, args, at),
        }
    }

    /// An alias read again with its type arguments, in the scope of the module that declares it.
    fn read_alias(&mut self, alias: &DeferredAlias, args: &[TypeId], at: Span) -> TypeId {
        let key = (alias.module, alias.body.span().lo, args.to_vec());
        if let Some(done) = self.deferred_reads_done.get(&key) {
            return *done;
        }
        // A read of the same alias with the same arguments inside itself is a reference to what this one gives.
        let (reference, generic) = self.reference_to_alias(alias, args);
        self.deferred_reads_done.insert(key.clone(), reference);
        let ty = if alias.module == self.file {
            self.read_deferred(alias.params.as_ref(), &alias.body, args, at)
        } else {
            self.read_abroad(alias, args, at)
        };
        let ty = self.without_reference(alias, ty, reference, at);
        self.types.set_generic_body(generic, ty);
        self.deferred_reads_done.insert(key, ty);
        ty
    }

    /// The type that stands for `alias` with the arguments `args` while it is read, and the generic that opens it.
    fn reference_to_alias(&mut self, alias: &DeferredAlias, args: &[TypeId]) -> (TypeId, u32) {
        let mut params: Vec<u32> = args.iter().flat_map(|ty| self.types.every_param(*ty)).collect();
        params.sort_unstable();
        params.dedup();
        let own = params.iter().map(|param| self.types.intern(Type::Param(*param))).collect();
        let shown: Vec<String> = args.iter().map(|ty| self.types.display(*ty)).collect();
        let shown = if shown.is_empty() { String::new() } else { format!("<{}>", shown.join(", ")) };
        let whole = format!("{}{shown}", alias.name);
        let generic = self.types.new_generic(if params.is_empty() { &whole } else { &alias.name }, params);
        let reference = self.types.intern(Type::Instance { generic, args: own });
        self.types.set_name(reference, &whole);
        (reference, generic)
    }

    /// `ty`, what an alias read at `at` gives, without `reference`, itself. One that is nothing else has no end (TS2589).
    fn without_reference(&mut self, alias: &DeferredAlias, ty: TypeId, reference: TypeId, at: Span) -> TypeId {
        if ty == reference {
            // One without type parameters is TS2456, which `alias_cycles.rs` reports.
            if alias.params.is_none() {
                return well_known::ERROR;
            }
            let message = "Type instantiation is excessively deep and possibly infinite.".to_owned();
            self.report_official(2589, at, message);
            return well_known::ERROR;
        }
        self.without(ty, &[reference])
    }

    /// An alias of another module, read among that module's names; its own errors are reported there.
    fn read_abroad(&mut self, alias: &DeferredAlias, args: &[TypeId], at: Span) -> TypeId {
        let found = std::mem::take(&mut self.diagnostics);
        let read = |checker: &mut Self| checker.read_deferred(alias.params.as_ref(), &alias.body, args, at);
        let ty = self.in_module(alias.module, read);
        self.diagnostics = found;
        ty.unwrap_or(well_known::ERROR)
    }

    /// An alias read again at a use: its type parameters bound to the arguments (or their defaults) in a scope of
    /// their own, and its body resolved there. A chain of such reads deeper than the official compiler allows is
    /// TS2589.
    fn read_deferred(
        &mut self,
        params: Option<&rtc_swc::ast::TsTypeParamDecl>,
        body: &TsType,
        args: &[TypeId],
        at: Span,
    ) -> TypeId {
        const MAX_DEPTH: usize = 50;
        if self.deferred_depth >= MAX_DEPTH {
            let message = "Type instantiation is excessively deep and possibly infinite.".to_owned();
            self.report_official(2589, at, message);
            return well_known::ERROR;
        }
        self.deferred_depth += 1;
        self.push_scope();
        let names: Vec<String> = params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()).collect();
        self.deferred_params.push(names);
        for (i, param) in params.iter().flat_map(|p| &p.params).enumerate() {
            let ty = match args.get(i) {
                Some(arg) => *arg,
                None => param.default.as_deref().map_or(well_known::UNKNOWN, |d| self.resolve(d)),
            };
            self.declare_type(&param.name.sym, ty);
        }
        let ty = self.resolve(body);
        self.deferred_params.pop();
        self.pop_scope();
        self.deferred_depth -= 1;
        ty
    }

    /// The type a type name refers to; the error type for a name neither the program nor the library declares, which
    /// `type_names.rs` reports.
    pub(crate) fn named_type(&mut self, name: &rtc_swc::ast::Ident) -> TypeId {
        let found = self.lookup_type(&name.sym).or_else(|| self.library_type(&name.sym));
        found.unwrap_or(well_known::ERROR)
    }

    /// The readonly form of an array or tuple type.
    fn readonly(&mut self, ty: TypeId) -> TypeId {
        let ty = self.opened(ty);
        match self.types.get(ty).clone() {
            Type::Array { element, .. } => self.types.intern(Type::Array { element, readonly: true }),
            Type::Tuple { elements, shape, .. } => self.types.intern(Type::Tuple { elements, readonly: true, shape }),
            _ => ty,
        }
    }

    /// A property signature whose name an earlier one of the same type literal has: TS2300 at both, and TS2717 at
    /// this one when its type differs.
    fn duplicate_member(&mut self, earlier: &[(Property, Span)], name: &str, ty: TypeId, at: Span) {
        let Some((first, first_span)) = earlier.iter().find(|(p, _)| p.name == name) else { return };
        let (first, first_span) = (first.clone(), *first_span);
        let message = format!("Duplicate identifier '{name}'.");
        if !earlier.iter().filter(|(p, _)| p.name == name).skip(1).any(|_| true) {
            self.report(codes::DUPLICATE, first_span, message.clone());
        }
        self.report(codes::DUPLICATE, at, message);
        if first.ty != ty && first.ty != well_known::ERROR && ty != well_known::ERROR {
            let (was, now) = (self.types.display(first.ty), self.types.display(ty));
            let message = format!(
                "Subsequent property declarations must have the same type.  Property '{name}' must be of type '{was}', but here has type '{now}'."
            );
            self.report_numbered(codes::DUPLICATE, 2717, at, message);
        }
    }

    /// A type literal. The official compiler reads no narrowing inside one: `typeof a` there is `a`'s declared type.
    fn type_literal(&mut self, literal: &rtc_swc::ast::TsTypeLit) -> TypeId {
        self.declared.type_literal_depth += 1;
        let ty = self.object_type(&literal.members, false);
        self.declared.type_literal_depth -= 1;
        ty
    }

    /// The type of a method signature: an object with its one call signature.
    fn method_signature_type(&mut self, m: &rtc_swc::ast::TsMethodSignature) -> TypeId {
        let type_params = self.type_param_list(m.type_params.as_deref());
        self.with_type_params(m.type_params.as_deref(), |c| {
            let (this, params) = c.split_this(&m.params);
            let params = c.fn_params(params);
            let ret = m.type_ann.as_ref().map_or(well_known::ERROR, |t| c.resolve(&t.type_ann));
            let predicate = c.predicate(m.type_ann.as_deref(), &params);
            let calls = vec![Signature { type_params, predicate, method: true, this, ..Signature::new(params, ret) }];
            c.types.intern(Type::Object { properties: Vec::new(), calls })
        })
    }

    /// A call or construct signature of a type literal or an interface.
    pub(crate) fn signature_decl(
        &mut self,
        params: &[TsFnParam],
        annotation: Option<&rtc_swc::ast::TsTypeAnn>,
        type_params: Option<&rtc_swc::ast::TsTypeParamDecl>,
    ) -> Signature {
        let ids = self.type_param_list(type_params);
        self.with_type_params(type_params, |checker| {
            let (this, params) = checker.split_this(params);
            let params = checker.fn_params(params);
            let ret = annotation.map_or(well_known::ERROR, |t| checker.resolve(&t.type_ann));
            let predicate = checker.predicate(annotation, &params);
            Signature { type_params: ids, predicate, this, ..Signature::new(params, ret) }
        })
    }

    /// A constructor type, `new (x: A) => B`: an object with that construct signature.
    fn constructor_type(&mut self, constructor: &rtc_swc::ast::TsConstructorType) -> TypeId {
        let type_params = self.type_param_list(constructor.type_params.as_deref());
        let signature = self.with_type_params(constructor.type_params.as_deref(), |c| {
            let params = c.fn_params(&constructor.params);
            let ret = c.resolve(&constructor.type_ann.type_ann);
            Signature { type_params, ..Signature::new(params, ret) }
        });
        self.construct_object(vec![signature], constructor.is_abstract)
    }

    /// An object type whose construct signatures are `signatures`, of an `abstract new` type when `is_abstract`.
    pub(crate) fn construct_object(&mut self, signatures: Vec<Signature>, is_abstract: bool) -> TypeId {
        let function = self.types.intern(Type::Object { properties: Vec::new(), calls: signatures });
        let key = if is_abstract { crate::intern::ABSTRACT_CONSTRUCT_KEY } else { crate::intern::CONSTRUCT_KEY };
        let property = Property { readonly: true, ..Property::new(key, function) };
        self.types.intern(Type::Object { properties: vec![property], calls: Vec::new() })
    }

    /// A function type, `(x: A) => B`.
    fn function_type(&mut self, function: &rtc_swc::ast::TsFnType) -> TypeId {
        let type_params = self.type_param_list(function.type_params.as_deref());
        self.with_type_params(function.type_params.as_deref(), |c| {
            let (this, params) = c.split_this(&function.params);
            let params = c.fn_params(params);
            let ret = c.resolve(&function.type_ann.type_ann);
            let predicate = c.predicate(Some(&function.type_ann), &params);
            c.types.intern(Type::Object {
                properties: Vec::new(),
                calls: vec![Signature { type_params, predicate, this, ..Signature::new(params, ret) }],
            })
        })
    }

    /// A property signature as a property: TS7008 without a type, and the duplicates of `signatures`.
    fn property_signature(
        &mut self,
        p: &rtc_swc::ast::TsPropertySignature,
        signatures: &mut Vec<(Property, Span)>,
    ) -> Option<Property> {
        if p.type_ann.is_none()
            && let Some((name, at)) = self.signature_name(&p.key, p.computed)
        {
            let message = format!("Member '{name}' implicitly has an 'any' type.");
            self.report_numbered(codes::IMPLICIT_ANY, 7008, at, message);
        }
        let ty = p.type_ann.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
        if let Some(name) = self.member_key_name(&p.key, p.computed) {
            // A computed key is reported from its `[`.
            let at = self.signature_name(&p.key, p.computed).map_or(p.key.span(), |(_, at)| at);
            self.duplicate_member(signatures, &name, ty, at);
            signatures.push((Property::new(name.clone(), ty), at));
            return Some(Property { optional: p.optional, readonly: p.readonly, ..Property::new(name, ty) });
        }
        None
    }

    /// The object type of the members of a type literal or an interface.
    pub fn object_type(&mut self, members: &[TsTypeElement], interface: bool) -> TypeId {
        let (properties, calls) = self.object_members(members, interface);
        self.types.object(properties, calls)
    }

    /// Checks the computed keys of the members of a type literal or an interface.
    fn computed_member_keys(&mut self, members: &[TsTypeElement], interface: bool) {
        for member in members {
            let key = match member {
                TsTypeElement::TsPropertySignature(p) if p.computed => &p.key,
                TsTypeElement::TsMethodSignature(m) if m.computed => &m.key,
                _ => continue,
            };
            self.computed_member_key(key, interface);
        }
    }

    /// The properties, in declaration order, and the call signatures of the members of a type literal or an interface.
    pub(crate) fn object_members(
        &mut self,
        members: &[TsTypeElement],
        interface: bool,
    ) -> (Vec<Property>, Vec<Signature>) {
        self.computed_member_keys(members, interface);
        let mut properties = Vec::new();
        // The property signatures met so far, with the spans of their names, for duplicates.
        let mut signatures: Vec<(Property, Span)> = Vec::new();
        // The methods met so far: a method declared again is an overload of it.
        let mut methods: Vec<String> = Vec::new();
        let mut calls = Vec::new();
        for member in members {
            match member {
                TsTypeElement::TsPropertySignature(p) => {
                    if let Some(property) = self.property_signature(p, &mut signatures) {
                        properties.push(property);
                    }
                }
                TsTypeElement::TsMethodSignature(m) => {
                    if m.type_ann.is_none()
                        && let Some((name, at)) = self.signature_name(&m.key, m.computed)
                    {
                        let message = format!(
                            "'{name}', which lacks return-type annotation, implicitly has an 'any' return type."
                        );
                        self.report_numbered(codes::IMPLICIT_ANY, 7010, at, message);
                    }
                    let ty = self.method_signature_type(m);
                    if let Some(name) = self.member_key_name(&m.key, m.computed) {
                        self.add_method(&mut properties, &mut methods, name, ty, m.optional);
                    }
                }
                TsTypeElement::TsCallSignatureDecl(c) => {
                    self.check_signature_return(c.type_ann.is_none(), "Call", c.span);
                    calls.push(self.signature_decl(&c.params, c.type_ann.as_deref(), c.type_params.as_deref()));
                }
                // `new (x: A): B` is kept as a member no program can name, so `new` and relations can read it.
                TsTypeElement::TsConstructSignatureDecl(c) => {
                    self.check_signature_return(c.type_ann.is_none(), "Construct", c.span);
                    let signature = self.signature_decl(&c.params, c.type_ann.as_deref(), c.type_params.as_deref());
                    let ty = self.types.intern(Type::Object { properties: Vec::new(), calls: vec![signature] });
                    self.add_method(&mut properties, &mut methods, crate::intern::CONSTRUCT_KEY.to_owned(), ty, false);
                }
                TsTypeElement::TsGetterSignature(getter) => {
                    properties.extend(self.getter_signature(getter, members));
                }
                TsTypeElement::TsSetterSignature(setter) => {
                    properties.extend(self.setter_signature(setter, members));
                }
                TsTypeElement::TsIndexSignature(index) => properties.extend(self.index_signature(index)),
            }
        }
        (properties, calls)
    }

    /// A call (TS7020) or construct (TS7013) signature without a return type returns `any` implicitly.
    fn check_signature_return(&mut self, missing: bool, kind: &str, at: Span) {
        if missing {
            let number = if kind == "Call" { 7020 } else { 7013 };
            let message =
                format!("{kind} signature, which lacks return-type annotation, implicitly has an 'any' return type.");
            self.report_numbered(codes::IMPLICIT_ANY, number, at, message);
        }
    }

    /// A method signature: a new property, or one more overload of the method of that name met before.
    fn add_method(
        &mut self,
        properties: &mut Vec<Property>,
        methods: &mut Vec<String>,
        name: String,
        ty: TypeId,
        optional: bool,
    ) {
        let earlier = methods.contains(&name).then(|| properties.iter().position(|p| p.name == name)).flatten();
        let Some(at) = earlier else {
            methods.push(name.clone());
            properties.push(Property { optional, ..Property::new(name, ty) });
            return;
        };
        properties[at].ty = self.types.with_call(properties[at].ty, ty);
    }

    /// The name of a signature's key as messages write it, with where it starts: a name, a string, a number, or a
    /// computed key's source text between brackets (from its `[`, which the key's span leaves out).
    pub(crate) fn signature_name(&self, key: &Expr, computed: bool) -> Option<(String, Span)> {
        if !computed {
            let name = match key {
                Expr::Lit(Lit::Num(n)) => Some(n.value.to_string()),
                other => key_name(other),
            }?;
            return Some((name, key.span()));
        }
        let span = key.span();
        let (start, end) = (offset(span.lo) as usize, offset(span.hi) as usize);
        let text = self.modules.get(self.file)?.text.as_str();
        let bracket = text.get(..start)?.rfind('[')?;
        let lo = BytePos(span.lo.0 - u32::try_from(start - bracket).ok()?);
        Some((format!("[{}]", text.get(start..end)?), Span { lo, hi: span.hi }))
    }

    /// A computed key of a type literal or an interface that is not a name or a chain of reads must have a literal or
    /// `unique symbol` type (TS1170 and TS1169).
    fn computed_member_key(&mut self, key: &Expr, interface: bool) {
        fn entity(expr: &Expr) -> bool {
            match expr {
                Expr::Ident(_) => true,
                Expr::Member(member) => {
                    matches!(member.prop, rtc_swc::ast::MemberProp::Ident(_)) && entity(&member.obj)
                }
                _ => false,
            }
        }
        if entity(key) {
            return;
        }
        let reported = self.diagnostics.len();
        let ty = self.check_expr(key, None);
        // While a list of declarations is hoisted its values are not declared yet: their names mean nothing here.
        if self.building_types {
            self.diagnostics.drain(reported..);
        }
        if ty == well_known::ERROR || crate::literal_keys::is_literal_expr(key) {
            return;
        }
        let (official, place) = if interface { (1169, "an interface") } else { (1170, "a type literal") };
        let message = format!(
            "A computed property name in {place} must refer to an expression whose type is a literal type or a 'unique symbol' type."
        );
        // The official compiler reports the whole computed name, from its `[`, which the key's span leaves out.
        let span = key.span();
        let start = offset(span.lo) as usize;
        let bracket = self.modules.get(self.file).and_then(|m| m.text.get(..start)?.rfind('['));
        let lo = bracket.map_or(span.lo, |b| BytePos(span.lo.0 - u32::try_from(start - b).unwrap_or(0)));
        self.report_official(official, Span { lo, hi: span.hi }, message);
    }

    fn fn_params(&mut self, params: &[TsFnParam]) -> Vec<Parameter> {
        // `this` says what a call needs before the dot; it is no argument.
        let is_this = |param: &&TsFnParam| matches!(param, TsFnParam::Ident(binding) if &*binding.id.sym == "this");
        params
            .iter()
            .filter(|param| !is_this(param))
            .map(|param| match param {
                TsFnParam::Ident(binding) if binding.type_ann.is_none() => {
                    let message = format!("Parameter '{}' implicitly has an 'any' type.", binding.id.sym);
                    self.report(codes::IMPLICIT_ANY, binding.id.span, message);
                    Parameter {
                        name: binding.id.sym.to_string(),
                        ty: well_known::ERROR,
                        optional: binding.id.optional,
                        rest: false,
                    }
                }
                TsFnParam::Rest(rest) if rest.type_ann.is_none() => {
                    if let Pat::Ident(binding) = rest.arg.as_ref() {
                        let message = format!("Rest parameter '{}' implicitly has an 'any[]' type.", binding.id.sym);
                        let at = Span { lo: rest.dot3_token.lo, hi: rest.span.hi };
                        self.report_numbered(codes::IMPLICIT_ANY, 7019, at, message);
                    } else {
                        // A pattern without a type: each of its names is an untyped binding element (TS7031).
                        let mut names = Vec::new();
                        crate::patterns::pattern_names(&rest.arg, &mut names);
                        for (name, span) in names {
                            let message = format!("Binding element '{name}' implicitly has an 'any' type.");
                            self.report_numbered(codes::IMPLICIT_ANY, 7031, span, message);
                        }
                    }
                    Parameter { rest: true, ..patterned(&rest.arg) }
                }
                TsFnParam::Ident(binding) => Parameter {
                    name: binding.id.sym.to_string(),
                    ty: binding.type_ann.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann)),
                    optional: binding.id.optional,
                    rest: false,
                },
                TsFnParam::Rest(rest) => Parameter {
                    name: crate::patterns::written_name(&rest.arg),
                    ty: rest.type_ann.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann)),
                    optional: false,
                    rest: true,
                },
                TsFnParam::Array(pattern) => patterned(&Pat::Array(pattern.clone())),
                TsFnParam::Object(pattern) => patterned(&Pat::Object(pattern.clone())),
            })
            .collect()
    }
}

/// The byte offset of `pos` in its file.
pub(crate) fn offset(pos: BytePos) -> u32 {
    pos.0.saturating_sub(FIRST)
}

/// The name of a property key that is a name or a string.
impl Checker {
    /// The name of a member of a type literal or an interface: its written name, or for a computed key the
    /// well-known symbol (`[Symbol.iterator]`) or the literal its type is (`[k]` with `const k = "a"`).
    pub(crate) fn member_key_name(&self, key: &Expr, computed: bool) -> Option<String> {
        if !computed {
            return match key {
                Expr::Lit(Lit::Num(n)) => Some(n.value.to_string()),
                _ => key_name(key),
            };
        }
        if let Expr::Member(member) = key
            && let (Expr::Ident(symbol), rtc_swc::ast::MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop)
            && &*symbol.sym == "Symbol"
        {
            return Some(format!("[Symbol.{}]", name.sym));
        }
        match key {
            Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
            Expr::Lit(Lit::Num(n)) => Some(n.value.to_string()),
            _ => self
                .constant_key_name(key)
                .or_else(|| self.enum_key_name(key))
                .or_else(|| self.literal_name(self.ir.type_of(self.file, key)?)),
        }
    }
}

pub(crate) fn key_name(key: &Expr) -> Option<String> {
    match key {
        Expr::Ident(ident) => Some(ident.sym.to_string()),
        Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        Expr::Lit(Lit::Num(n)) => Some(crate::enum_constants::number_text(n.value)),
        _ => None,
    }
}

fn keyword_type(kind: TsKeywordTypeKind) -> TypeId {
    match kind {
        TsKeywordTypeKind::TsNumberKeyword => well_known::NUMBER,
        TsKeywordTypeKind::TsStringKeyword => well_known::STRING,
        TsKeywordTypeKind::TsBooleanKeyword => well_known::BOOLEAN,
        TsKeywordTypeKind::TsBigIntKeyword => well_known::BIGINT,
        TsKeywordTypeKind::TsSymbolKeyword => well_known::SYMBOL,
        TsKeywordTypeKind::TsVoidKeyword => well_known::VOID,
        TsKeywordTypeKind::TsUndefinedKeyword => well_known::UNDEFINED,
        TsKeywordTypeKind::TsNullKeyword => well_known::NULL,
        TsKeywordTypeKind::TsNeverKeyword => well_known::NEVER,
        TsKeywordTypeKind::TsUnknownKeyword => well_known::UNKNOWN,
        TsKeywordTypeKind::TsObjectKeyword => well_known::NON_PRIMITIVE,
        // `any` relates to everything as the error type does; 003 rejects it after checking.
        _ => well_known::ERROR,
    }
}

/// The closest of `candidates` to `name`, as the official compiler suggests one ("Did you mean ...?"): within about
/// 40 % of the name's length in edit distance, where an insertion or a deletion costs one, a substitution two and a
/// case change a tenth. Distances count in tenths.
pub(crate) fn suggestion<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let length = name.chars().count();
    let max_length_difference = (length * 34 / 100).max(2);
    let mut best_distance = (length * 4 / 10 + 1) * TENTHS;
    let mut best = None;
    for candidate in candidates {
        let candidate_length = candidate.chars().count();
        if candidate == name || candidate_length.abs_diff(length) > max_length_difference {
            continue;
        }
        if candidate_length < 3 && candidate.to_lowercase() != name.to_lowercase() {
            continue;
        }
        if let Some(distance) = distance_within(name, candidate, best_distance - 1) {
            best_distance = distance;
            best = Some(candidate);
        }
    }
    best
}

/// A unit of edit distance in [`suggestion`], counted in tenths so a case change costs one.
const TENTHS: usize = 10;

/// The edit distance of `a` and `b` in tenths, if it is at most `max`: an insertion or a deletion costs ten, a
/// substitution twenty and a case change one.
fn distance_within(a: &str, b: &str, max: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut previous: Vec<usize> = (0..=b.len()).map(|j| j * TENTHS).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![(i + 1) * TENTHS; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitution = if ca == cb {
                0
            } else if ca.to_lowercase().eq(cb.to_lowercase()) {
                1
            } else {
                // A substitution costs two edits, as an insertion and a deletion would.
                2 * TENTHS
            };
            current[j + 1] = (previous[j] + substitution).min(previous[j + 1] + TENTHS).min(current[j] + TENTHS);
        }
        previous = current;
    }
    let distance = previous[b.len()];
    (distance <= max).then_some(distance)
}

/// A parameter without a type, called as its pattern is written.
fn patterned(pat: &Pat) -> Parameter {
    Parameter { name: crate::patterns::written_name(pat), ty: well_known::ERROR, optional: false, rest: false }
}
