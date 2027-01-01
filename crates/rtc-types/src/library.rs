//! The declarations of the standard library: each of its files is hoisted in a scope of its own the
//! first time a program names something it declares. Their types and values are what a name no scope of the program
//! binds stands for.

use std::sync::Arc;

use rtc_swc::ast::{Decl, Expr, Ident, MemberProp, Module, ModuleItem, Pat, Stmt};
use rtc_syntax::parse::{FileKind, parse_file};

use crate::binder::{Checker, Generic, Scope};
use crate::builtins::{lib_type, lib_value};
use crate::intern::{Property, Type, TypeId};
use crate::namespaces::NamedType;

/// How many files the library has.
pub(crate) const FILES: usize = 3;

/// The declarations the checker reads: a program that names nothing of a file does not pay for it.
const TEXTS: [&str; FILES] =
    [include_str!("../data/lib.d.ts"), include_str!("../data/globals.d.ts"), include_str!("../data/web.d.ts")];

/// The names that the web standards give to every module, their types among them. A program does not see what rt declares
/// besides them, as the type of the option `jar` of `fetch`.
pub fn web_names() -> impl Iterator<Item = &'static str> {
    let [.., web] = TEXTS;
    let kinds = ["declare var ", "declare function ", "interface ", "type "];
    let names = web.lines().filter_map(move |line| {
        let rest = kinds.iter().find_map(|kind| line.strip_prefix(kind))?;
        rest.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$').next()
    });
    names.filter(|name| lib_type(name) || lib_value(name))
}

/// The error classes, a module of the programs that name one of them.
pub const ERRORS: &str = include_str!("../data/errors.ts");

/// The name of that module.
pub(crate) const ERRORS_NAME: &str = "rt:errors.ts";

/// The classes it declares.
const ERROR_CLASSES: [&str; 9] = [
    "Error",
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "URIError",
    "EvalError",
    "AggregateError",
    "SuppressedError",
];

/// The index the first file of the library has in the tables keyed by file, which no file of a program has; the others
/// come before it.
pub(crate) const LIBRARY_FILE: usize = usize::MAX;

/// Whether `file` is one of the library.
pub(crate) fn is_library_file(file: usize) -> bool {
    file > LIBRARY_FILE - FILES
}

/// How the names of the types of the namespace `Intl` start in the declarations of the library.
const INTL: &str = "Intl$";

/// The members of the library's objects that a later version of the language adds, with that version (TS2550).
const LATER: &[(&str, &str, &str)] =
    &[("MapConstructor", "getOrInsert", "esnext"), ("SymbolConstructor", "metadata", "esnext")];

thread_local! {
    /// The parsed declarations, shared by the checkers of a thread.
    static MODULES: [std::cell::OnceCell<Arc<Module>>; FILES] = const { [const { std::cell::OnceCell::new() }; FILES] };
}

/// The parsed declarations of a file of the library.
fn module(file: usize) -> Arc<Module> {
    let parse = || Arc::new(parse_file(TEXTS[file].as_bytes(), FileKind::Dts).program.expect("the library parses"));
    MODULES.with(|modules| Arc::clone(modules[file].get_or_init(parse)))
}

/// The names the library's declarations declare, sorted, each with the file that declares it.
fn declared_names() -> &'static [(&'static str, usize)] {
    static NAMES: std::sync::OnceLock<Vec<(&'static str, usize)>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let heads = ["interface ", "type ", "declare var ", "declare function "];
        let mut names: Vec<(&'static str, usize)> = TEXTS
            .iter()
            .enumerate()
            .flat_map(|(file, text)| text.lines().map(move |line| (file, line)))
            .filter_map(|(file, line)| Some((file, heads.iter().find_map(|head| line.strip_prefix(head))?)))
            .filter_map(|(file, rest)| {
                Some((rest.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).next()?, file))
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    })
}

/// The file of the library that declares `name`.
fn file_of(name: &str) -> Option<usize> {
    let names = declared_names();
    names.binary_search_by_key(&name, |(declared, _)| *declared).ok().map(|at| names[at].1)
}

/// Whether the library has a declaration of `name`, or a class of its own for an error.
pub(crate) fn declares(name: &str) -> bool {
    file_of(name).is_some() && !name.starts_with(INTL) || ERROR_CLASSES.contains(&name)
}

/// The version of the language that adds member `name` to the library type `owner`.
pub(crate) fn added_later(owner: &str, name: &str) -> Option<&'static str> {
    LATER.iter().find(|(o, n, _)| *o == owner && *n == name).map(|(_, _, version)| *version)
}

/// The members of an array that TypeScript declares to return `this`, and the declarations of rt `T[]`.
const GIVE_THE_ARRAY: [&str; 3] = ["copyWithin", "fill", "sort"];

impl Checker {
    /// The class of the error module `ident` reads: the module that reads it imports that one.
    pub(crate) fn error_class(&mut self, ident: &Ident) -> Option<TypeId> {
        let module = self.error_module(&ident.sym)?;
        let symbol = self.modules[module].scope.as_ref()?.value_of(&ident.sym)?;
        self.ir.reference(self.file, ident, symbol);
        self.needs(module);
        Some(self.symbols[symbol].ty)
    }

    /// The type of the value that every program has under `name`.
    pub(crate) fn global_value(&mut self, name: &str) -> Option<TypeId> {
        if let Some(module) = self.error_module(name) {
            let class = self.modules[module].scope.as_ref()?.value_of(name)?;
            return Some(self.symbols[class].ty);
        }
        crate::builtins::global(&mut self.types, name).or_else(|| self.library_value(name))
    }

    /// The module of the error classes, when `name` is one of them.
    fn error_module(&self, name: &str) -> Option<usize> {
        self.declared.errors.filter(|_| ERROR_CLASSES.contains(&name))
    }

    /// The scope of the file of the library that declares `name`, hoisted the first time one of its names is read.
    fn open_library(&mut self, name: &str) -> Option<&Scope> {
        let file = file_of(name)?;
        // A file that is being hoisted needs none of those after it: opening one would read it half built.
        if self.file > LIBRARY_FILE - file {
            return None;
        }
        self.open_file(file);
        self.declared.library[file].as_ref()
    }

    /// Hoists a file of the library, and those before it, unless it is open.
    fn open_file(&mut self, file: usize) {
        if self.declared.library[file].is_none() {
            // A file names types of those before it, which are open by then, and none of those after it.
            if let Some(before) = file.checked_sub(1) {
                self.open_file(before);
            }
            // While it is being hoisted its names are found in its own scope, which is the open one.
            self.declared.library[file] = Some(Scope::default());
            let scope = self.library_scope(file);
            self.declared.library[file] = Some(scope);
            self.record_library_generics();
        }
    }

    /// The scope of the file of the library that declares `name`, when it is open.
    pub(crate) fn library_scope_of(&self, name: &str) -> Option<&Scope> {
        self.declared.library[file_of(name)?].as_ref()
    }

    /// The scope the library's declarations make, built apart from the program being checked.
    fn library_scope(&mut self, library: usize) -> Scope {
        let module = &module(library);
        let scopes = std::mem::replace(&mut self.scopes, vec![Scope::default()]);
        let file = std::mem::replace(&mut self.file, LIBRARY_FILE - library);
        let building = std::mem::replace(&mut self.building_types, true);
        let deferred = std::mem::take(&mut self.deferred_params);
        let statics = std::mem::take(&mut self.static_params);
        let keys = std::mem::take(&mut self.declared.pending_keys);
        let reported = self.diagnostics.len();
        self.hoist_module(module);
        for item in &module.body {
            let ModuleItem::Stmt(Stmt::Decl(Decl::Var(var))) = item else { continue };
            for declarator in &var.decls {
                let Pat::Ident(binding) = &declarator.name else { continue };
                let (Some(symbol), Some(annotation)) = (self.lookup_local(&binding.id.sym), &binding.type_ann) else {
                    continue;
                };
                self.symbols[symbol].ty = self.resolve(&annotation.type_ann);
                self.symbols[symbol].reached = true;
                self.mark_assigned(symbol);
            }
        }
        self.diagnostics.truncate(reported);
        self.declared.pending_keys = keys;
        self.static_params = statics;
        self.deferred_params = deferred;
        self.building_types = building;
        self.file = file;
        let mut library = std::mem::replace(&mut self.scopes, scopes);
        library.pop().unwrap_or_default()
    }

    /// Runs `work` among the names of a file of the library, `file`, alone.
    pub(crate) fn in_library<T>(&mut self, file: usize, work: impl FnOnce(&mut Self) -> T) -> T {
        let scopes = std::mem::replace(&mut self.scopes, vec![Scope::default()]);
        let outer = std::mem::replace(&mut self.file, file);
        let done = work(self);
        self.file = outer;
        self.scopes = scopes;
        done
    }

    /// The type the library declares under `name`: an error class, or an instance of its own for a type without
    /// parameters, whose members are read when they are needed.
    pub(crate) fn library_type(&mut self, name: &str) -> Option<TypeId> {
        if self.is_hidden(name) {
            return None;
        }
        if let Some(module) = self.error_module(name) {
            return self.modules[module].scope.as_ref()?.type_of(name);
        }
        self.open_library(name)?.type_of(name)
    }

    /// Whether class `id` is one of the library.
    pub(crate) fn is_library_class(&self, id: u32) -> bool {
        self.declared.errors == Some(self.classes[id as usize].file)
    }

    /// The class `name` of the library.
    pub(crate) fn library_class(&mut self, name: &str) -> Option<u32> {
        let instance = self.library_type(name)?;
        let ids = (0..self.classes.len()).filter_map(|id| u32::try_from(id).ok());
        ids.filter(|id| self.is_library_class(*id)).find(|id| self.classes[*id as usize].instance == instance)
    }

    /// The type parameters and the interner's index of the generic type the library declares under `name`.
    pub(crate) fn library_generic_type(&mut self, name: &str) -> Option<(Vec<u32>, u32)> {
        if self.is_hidden(name) {
            return None;
        }
        self.open_library(name)?.generic_of(name).filter(|(params, _)| !params.is_empty())
    }

    /// Whether `name` is one that the library gives to a type of a namespace and the file being checked is not of it.
    fn is_hidden(&self, name: &str) -> bool {
        name.starts_with(INTL) && !is_library_file(self.file)
    }

    /// Whether the file being checked is one that comes with rt and that every program has: one of the library, or a
    /// module of the language core or of the web standards. A program does not see the names that it declares.
    pub(crate) fn is_own_declaration(&self) -> bool {
        self.comes_with_rt(self.file)
    }

    /// Whether `file` is one of the library, or a module of the language core or of the web standards.
    pub(crate) fn comes_with_rt(&self, file: usize) -> bool {
        is_library_file(file) || self.modules.get(file).is_some_and(|module| crate::lang::is_text_of_core(&module.text))
    }

    /// What the library declares as `name` in the namespace `Intl`.
    pub(crate) fn type_of_intl(&mut self, name: &str) -> NamedType {
        let name = format!("{INTL}{name}");
        let Some(scope) = self.open_library(&name) else { return NamedType::default() };
        let generic = scope.generic_of(&name).map(|(params, generic)| Generic::Instance(params, generic));
        NamedType { ty: scope.type_of(&name), generic, ..NamedType::default() }
    }

    /// How a message writes the type that is declared as `name`.
    pub(crate) fn shown_name<'n>(&self, name: &'n str) -> &'n str {
        name.strip_prefix(INTL).filter(|_| is_library_file(self.file)).unwrap_or(name)
    }

    /// The type of the value the library declares under `name`.
    pub(crate) fn library_value(&mut self, name: &str) -> Option<TypeId> {
        let symbol = self.open_library(name)?.value_of(name)?;
        Some(self.symbols[symbol].ty)
    }

    /// Whether the global scope has a value named `name`.
    pub(crate) fn has_library_value(&mut self, name: &str) -> bool {
        self.error_module(name).is_some() || ERROR_CLASSES.contains(&name) || self.library_value(name).is_some()
    }

    /// The type of the member `name` of an array of `element`, as the library declares it.
    pub(crate) fn array_member(&mut self, element: TypeId, readonly: bool, name: &str) -> Option<TypeId> {
        let this = self.types.intern(Type::Array { element, readonly });
        self.list_member((element, readonly), this, name)
    }

    /// The type of the member `name` of `this`, a list of `element` or of a type parameter over one, as the library
    /// declares it.
    pub(crate) fn list_member(
        &mut self,
        (element, readonly): (TypeId, bool),
        this: TypeId,
        name: &str,
    ) -> Option<TypeId> {
        if name == "length" {
            return Some(crate::intern::well_known::NUMBER);
        }
        let (_, generic) = self.library_generic_type(if readonly { "ReadonlyArray" } else { "Array" })?;
        if let Some(member) = self.open_member(generic, &[element], (this, name)) {
            return Some(member);
        }
        let instance = self.types.intern(Type::Instance { generic, args: vec![element] });
        let object = self.seen_from(instance, this);
        self.own_property(object, name).or_else(|| crate::builtins::object_member(&mut self.types, name))
    }

    /// The same for `tuple`, whose elements are of the type `element`: a member that gives the array itself gives the
    /// tuple.
    pub(crate) fn tuple_member(
        &mut self,
        tuple: TypeId,
        (element, readonly): (TypeId, bool),
        name: &str,
    ) -> Option<TypeId> {
        let member = self.list_member((element, readonly), tuple, name)?;
        let expanded = self.types.expand(member);
        let Type::Object { properties, calls } = self.types.get(expanded).clone() else { return Some(member) };
        if !GIVE_THE_ARRAY.contains(&name) {
            return Some(member);
        }
        let calls = calls.into_iter().map(|call| crate::intern::Signature { ret: tuple, ..call }).collect();
        Some(self.types.intern(Type::Object { properties, calls }))
    }

    /// The type of `callee`, a member of a union of arrays, of type `ty`: where the members of the union have no signature
    /// in common, what an array of any of their elements has, `(A | B)[]` for `A[] | B[]`.
    pub(crate) fn member_of_arrays(&mut self, callee: &Expr, ty: TypeId) -> TypeId {
        let Expr::Member(member) = crate::flow::unparenthesized(callee) else { return ty };
        let MemberProp::Ident(name) = &member.prop else { return ty };
        let apparent = self.apparent_callee(ty);
        if !matches!(self.types.get(apparent), Type::Union(_)) {
            return ty;
        }
        let object = self.ir.type_of(self.file, &member.obj).unwrap_or(ty);
        let object = self.non_null(object);
        let members: Vec<TypeId> = self.types.members(object).into_iter().map(|m| self.types.expand(m)).collect();
        if members.is_empty() || !members.iter().all(|m| self.is_array_like(*m)) {
            return ty;
        }
        let elements: Vec<TypeId> = members.iter().map(|m| self.array_element(*m)).collect();
        let is_readonly = |m: &TypeId| {
            matches!(self.types.get(*m), Type::Array { readonly: true, .. } | Type::Tuple { readonly: true, .. })
        };
        let readonly = members.iter().any(is_readonly);
        let element = self.types.union(&elements);
        self.array_member(element, readonly, &name.sym).unwrap_or(ty)
    }

    /// The element of an array, a tuple or an interface that extends an array.
    fn array_element(&mut self, array: TypeId) -> TypeId {
        self.own_property(array, crate::intern::NUMBER_INDEX_KEY).unwrap_or_else(|| self.element_of(array))
    }

    /// An array type as the object of its members, for an interface that extends `Array<T>`, whose `this` they name.
    pub(crate) fn array_as_object(&mut self, array: TypeId) -> TypeId {
        let this = self.declared.this_type.unwrap_or(array);
        self.array_seen_from(array, this)
    }

    /// An array type as the object of its members, those of a value of type `this`.
    pub(crate) fn array_seen_from(&mut self, array: TypeId, this: TypeId) -> TypeId {
        let Type::Array { element, readonly } = *self.types.get(array) else { return array };
        let mutating = if readonly { &[][..] } else { crate::builtins::MUTATING_ARRAY_MEMBERS };
        let names: Vec<&str> = crate::builtins::READONLY_ARRAY_MEMBERS.iter().chain(mutating).copied().collect();
        let mut properties: Vec<Property> = names
            .into_iter()
            .filter_map(|name| {
                let ty = self.list_member((element, readonly), this, name)?;
                Some(Property::new(name, ty))
            })
            .collect();
        properties.push(Property::new(crate::intern::NUMBER_INDEX_KEY, element));
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        self.types.intern(Type::Object { properties, calls: Vec::new() })
    }

    /// The type of `Object.freeze(value)`: a readonly array, a function as it is, or the object with its properties
    /// readonly, those written as literals keeping their literal types.
    pub(crate) fn frozen(&mut self, argument: &Expr, expected: Option<TypeId>) -> TypeId {
        // The elements of an array are read as the ones its context expects (`readonly [string, number][]`).
        let context = expected.filter(|ty| matches!(self.types.get(*ty), Type::Array { .. }));
        let ty = self.check_expr(argument, context);
        if let Type::Array { element, .. } = *self.types.get(ty) {
            return self.types.intern(Type::Array { element, readonly: true });
        }
        let Type::Object { properties, calls } = self.types.get(ty).clone() else { return ty };
        if !calls.is_empty() {
            return ty;
        }
        let literals = self.written_literals(argument);
        let properties = properties
            .into_iter()
            .map(|p| {
                let literal = literals.iter().find(|(name, _)| *name == p.name).map(|(_, ty)| *ty);
                Property { readonly: true, ty: literal.unwrap_or(p.ty), ..p }
            })
            .collect();
        self.types.intern(Type::Object { properties, calls })
    }

    /// The literal types of the values an object literal writes, by property.
    fn written_literals(&self, argument: &Expr) -> Vec<(String, TypeId)> {
        use rtc_swc::ast::{Prop, PropOrSpread};
        let Expr::Object(object) = crate::flow::unparenthesized(argument) else { return Vec::new() };
        let mut out = Vec::new();
        for prop in &object.props {
            if let PropOrSpread::Prop(prop) = prop
                && let Prop::KeyValue(kv) = prop.as_ref()
                && let (Some(name), Some(ty)) =
                    (crate::classes::prop_name(&kv.key), self.ir.type_of(self.file, &kv.value))
            {
                out.push((name, ty));
            }
        }
        out
    }
}
