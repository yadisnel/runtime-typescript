//! The declarations of the standard library (007 T021, FR-008): `data/lib.d.ts` is hoisted in a scope of its own the
//! first time a program names something the program does not declare. Its types and values are what a name no scope of
//! the program binds stands for.

use std::rc::Rc;

use rtc_swc::ast::{Decl, Expr, Ident, MemberProp, Module, ModuleItem, Pat, Stmt};
use rtc_syntax::parse::{FileKind, parse_file};

use crate::binder::{Checker, Scope};
use crate::intern::{Property, Type, TypeId};

/// The declarations the checker reads.
const TEXT: &str = include_str!("../data/lib.d.ts");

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

/// The index the library's file has in the tables keyed by file, which no file of a program has.
pub(crate) const LIBRARY_FILE: usize = usize::MAX;

/// The members of the library's objects that a later version of the language adds, with that version (TS2550).
const LATER: &[(&str, &str, &str)] = &[
    ("Intl", "DurationFormat", "es2025"),
    ("MapConstructor", "getOrInsert", "esnext"),
    ("Math", "f16round", "es2025"),
    ("RegExpConstructor", "escape", "es2025"),
];

thread_local! {
    /// The parsed declarations, shared by the checkers of a thread.
    static MODULE: Rc<Module> = Rc::new(
        parse_file(TEXT.as_bytes(), FileKind::Dts).program.expect("data/lib.d.ts parses"),
    );
}

/// The names the library's declarations declare, sorted.
fn declared_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let heads = ["interface ", "type ", "declare var ", "declare function "];
        let mut names: Vec<&'static str> = TEXT
            .lines()
            .filter_map(|line| heads.iter().find_map(|head| line.strip_prefix(head)))
            .filter_map(|rest| rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next())
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    })
}

/// The version of the language that adds member `name` to the library type `owner`.
pub(crate) fn added_later(owner: &str, name: &str) -> Option<&'static str> {
    LATER.iter().find(|(o, n, _)| *o == owner && *n == name).map(|(_, _, version)| *version)
}

impl Checker {
    /// The class of the error module `ident` reads: the module that reads it imports that one.
    pub(crate) fn error_class(&mut self, ident: &Ident) -> Option<TypeId> {
        let module = self.error_module(&ident.sym)?;
        let symbol = self.modules[module].scope.as_ref()?.value_of(&ident.sym)?;
        self.ir.reference(self.file, ident, symbol);
        let imports = &mut self.modules[self.file].imports;
        if !imports.contains(&module) {
            imports.push(module);
        }
        Some(self.symbols[symbol].ty)
    }

    /// The module of the error classes, when `name` is one of them.
    fn error_module(&self, name: &str) -> Option<usize> {
        self.declared.errors.filter(|_| ERROR_CLASSES.contains(&name))
    }

    /// Hoists the library's declarations the first time one of them is named; whether `name` is one.
    fn open_library(&mut self, name: &str) -> bool {
        if declared_names().binary_search(&name).is_err() {
            return false;
        }
        if self.declared.library.is_none() {
            // While it is being hoisted its names are found in its own scope, which is the open one.
            self.declared.library = Some(Scope::default());
            let scope = self.library_scope(&MODULE.with(Rc::clone));
            self.declared.library = Some(scope);
            self.record_library_generics();
        }
        true
    }

    /// The scope the library's declarations make, built apart from the program being checked.
    fn library_scope(&mut self, module: &Module) -> Scope {
        let scopes = std::mem::replace(&mut self.scopes, vec![Scope::default()]);
        let file = std::mem::replace(&mut self.file, LIBRARY_FILE);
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

    /// The type the library declares under `name`: an error class, or an instance of its own for a type without
    /// parameters, whose members are read when they are needed.
    pub(crate) fn library_type(&mut self, name: &str) -> Option<TypeId> {
        if let Some(module) = self.error_module(name) {
            return self.modules[module].scope.as_ref()?.type_of(name);
        }
        self.open_library(name).then(|| self.declared.library.as_ref().and_then(|scope| scope.type_of(name))).flatten()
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
        if !self.open_library(name) {
            return None;
        }
        self.declared.library.as_ref().and_then(|scope| scope.generic_of(name)).filter(|(params, _)| !params.is_empty())
    }

    /// The type of the value the library declares under `name`.
    pub(crate) fn library_value(&mut self, name: &str) -> Option<TypeId> {
        if !self.open_library(name) {
            return None;
        }
        let symbol = self.declared.library.as_ref().and_then(|scope| scope.value_of(name))?;
        Some(self.symbols[symbol].ty)
    }

    /// The type of the member `name` of an array of `element`, as the library declares it.
    pub(crate) fn array_member(&mut self, element: TypeId, readonly: bool, name: &str) -> Option<TypeId> {
        if name == "length" {
            return Some(crate::intern::well_known::NUMBER);
        }
        let (_, generic) = self.library_generic_type(if readonly { "ReadonlyArray" } else { "Array" })?;
        let instance = self.types.intern(Type::Instance { generic, args: vec![element] });
        let object = self.types.expand_once(instance);
        self.own_property(object, name).or_else(|| crate::builtins::object_member(&mut self.types, name))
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

    /// An array type as the object of its members, for an interface that extends `Array<T>`.
    pub(crate) fn array_as_object(&mut self, array: TypeId) -> TypeId {
        let Type::Array { element, readonly } = *self.types.get(array) else { return array };
        let mutating = if readonly { &[][..] } else { crate::builtins::MUTATING_ARRAY_MEMBERS };
        let names: Vec<&str> = crate::builtins::READONLY_ARRAY_MEMBERS.iter().chain(mutating).copied().collect();
        let mut properties: Vec<Property> = names
            .into_iter()
            .filter_map(|name| {
                let ty = self.array_member(element, readonly, name)?;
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
