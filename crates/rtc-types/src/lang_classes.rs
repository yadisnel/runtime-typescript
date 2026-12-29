//! The classes that `std/lang/` has for objects of the global scope (019 FR-005, FR-010, FR-012). A program is checked
//! with the interfaces of the library, whose errors are the official ones. Linking makes each interface another name of
//! its class, and each use of the global a use of the class, so what comes after finds only classes of a module.

use std::collections::HashMap;

use rtc_swc::ast::{CallExpr, Callee, Expr, ExprOrSpread, Ident, IdentName, MemberExpr, MemberProp, NewExpr};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::intern::{Property, Signature, Type, TypeId, well_known};
use crate::ir::{ClassIr, ModuleIr, Program, SymbolId};
use crate::lang::INTL;
use crate::lang_regexps::REGEXP;
use crate::lib_types::{ASYNC_ITERATOR, ITERATOR};

/// The module of the twelve classes of typed arrays.
const TYPED_ARRAYS: &str = "rt:lang/typed_arrays.ts";

/// The module of the classes with weak references.
const WEAK: &str = "rt:lang/weak.ts";

/// The module of the classes of `Intl`.
const INTL_CLASSES: &str = "rt:lang/intl.ts";

/// The modules of the web standards.
const EVENTS: &str = "rt:web/events.ts";
const SOCKET_EVENTS: &str = "rt:web/socket_events.ts";
const ABORTS: &str = "rt:web/abort.ts";
const URLS: &str = "rt:web/url.ts";
const HEADERS: &str = "rt:web/headers.ts";

/// The classes of the web standards, as [`CLASSES`].
const WEB_CLASSES: [(&str, &str, &str); 15] = [
    ("Event", "Event", EVENTS),
    ("CustomEvent", "CustomEvent", EVENTS),
    ("EventTarget", "EventTarget", EVENTS),
    ("MessageEvent", "MessageEvent", SOCKET_EVENTS),
    ("CloseEvent", "CloseEvent", SOCKET_EVENTS),
    ("AbortSignal", "AbortSignal", ABORTS),
    ("AbortController", "AbortController", ABORTS),
    ("DOMException", "DOMException", "rt:web/dom_exception.ts"),
    ("URL", "URL", URLS),
    ("URLSearchParams", "URLSearchParams", URLS),
    ("URLSearchParamsIterator", "Iterator", "rt:lang/iterator.ts"),
    ("Headers", "Headers", HEADERS),
    ("HeadersIterator", "Iterator", "rt:lang/iterator.ts"),
    ("Request", "Request", "rt:web/request.ts"),
    ("Response", "Response", "rt:web/response.ts"),
];

/// The name of each interface, that of its class, and the module that declares it.
const CLASSES: [(&str, &str, &str); 40] = [
    ("Map", "Map", "rt:lang/collections.ts"),
    ("Set", "Set", "rt:lang/collections.ts"),
    ("WeakMap", "WeakMap", WEAK),
    ("WeakSet", "WeakSet", WEAK),
    ("WeakRef", "WeakRef", WEAK),
    ("FinalizationRegistry", "FinalizationRegistry", WEAK),
    ("Date", "Date", "rt:lang/date.ts"),
    (REGEXP, REGEXP, "rt:lang/regexp.ts"),
    ("IteratorObject", "Iterator", "rt:lang/iterator.ts"),
    ("ArrayIterator", "Iterator", "rt:lang/iterator.ts"),
    ("MapIterator", "Iterator", "rt:lang/iterator.ts"),
    ("SetIterator", "Iterator", "rt:lang/iterator.ts"),
    ("StringIterator", "Iterator", "rt:lang/iterator.ts"),
    ("RegExpStringIterator", "Iterator", "rt:lang/iterator.ts"),
    ("Generator", "Generator", "rt:lang/generator.ts"),
    ("AsyncGenerator", "AsyncGenerator", "rt:lang/generator.ts"),
    ("Intl$SegmentIterator", "Iterator", "rt:lang/iterator.ts"),
    ("ArrayBuffer", "ArrayBuffer", "rt:lang/array_buffer.ts"),
    ("DataView", "DataView", "rt:lang/data_view.ts"),
    ("Int8Array", "Int8Array", TYPED_ARRAYS),
    ("Uint8Array", "Uint8Array", TYPED_ARRAYS),
    ("Uint8ClampedArray", "Uint8ClampedArray", TYPED_ARRAYS),
    ("Int16Array", "Int16Array", TYPED_ARRAYS),
    ("Uint16Array", "Uint16Array", TYPED_ARRAYS),
    ("Int32Array", "Int32Array", TYPED_ARRAYS),
    ("Uint32Array", "Uint32Array", TYPED_ARRAYS),
    ("Float16Array", "Float16Array", TYPED_ARRAYS),
    ("Float32Array", "Float32Array", TYPED_ARRAYS),
    ("Float64Array", "Float64Array", TYPED_ARRAYS),
    ("BigInt64Array", "BigInt64Array", TYPED_ARRAYS),
    ("BigUint64Array", "BigUint64Array", TYPED_ARRAYS),
    ("Intl$NumberFormat", "NumberFormat", INTL_CLASSES),
    ("Intl$DateTimeFormat", "DateTimeFormat", INTL_CLASSES),
    ("Intl$PluralRules", "PluralRules", INTL_CLASSES),
    ("Intl$Collator", "Collator", INTL_CLASSES),
    ("Intl$RelativeTimeFormat", "RelativeTimeFormat", INTL_CLASSES),
    ("Intl$ListFormat", "ListFormat", INTL_CLASSES),
    ("Intl$DisplayNames", "DisplayNames", INTL_CLASSES),
    ("Intl$Segmenter", "Segmenter", INTL_CLASSES),
    ("Intl$Segments", "Segments", INTL_CLASSES),
];

/// The static method of a class of typed arrays that makes one, and the one for a source with a length that is not
/// iterable.
const FROM: &str = "from";
const FROM_LIKE: &str = "from$like";

/// Whether what `expr` gives has a length and is not iterable.
pub(crate) fn has_length_alone(program: &mut Program, file: usize, expr: &Expr) -> bool {
    let Some(ty) = program.type_of(file, expr) else { return false };
    let ty = program.types.expand(ty);
    let Type::Object { properties, .. } = program.types.get(ty) else { return false };
    let has = |name: &str| properties.iter().any(|property| property.name == name);
    has("length") && !has(ITERATOR) && !has(ASYNC_ITERATOR)
}

/// The names that a program writes when it uses one of the classes.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    CLASSES.iter().map(|(_, class, module)| if *module == INTL_CLASSES { INTL } else { *class })
}

/// The names that a program writes when it uses one of the classes of the web standards.
pub(crate) fn web_names() -> impl Iterator<Item = &'static str> {
    WEB_CLASSES.iter().map(|(interface, ..)| *interface)
}

/// The name that linking gives to `member` when it is one of the classes of the namespace `Intl`.
pub(crate) fn name_in_intl(member: &str) -> Option<&'static str> {
    let is_it = |(_, class, module): &&(&str, &str, &str)| *module == INTL_CLASSES && *class == member;
    CLASSES.iter().find(is_it).map(|(interface, ..)| *interface)
}

/// Whether `name` is one that [`name_in_intl`] gives.
pub(crate) fn is_of_intl(name: &str) -> bool {
    CLASSES.iter().any(|(interface, _, module)| *module == INTL_CLASSES && *interface == name)
}

/// The names of the interfaces.
pub(crate) fn interfaces() -> impl Iterator<Item = &'static str> {
    CLASSES.iter().chain(&WEB_CLASSES).map(|(interface, ..)| *interface)
}

/// The classes that a program may use.
#[derive(Default)]
pub(crate) struct Classes {
    /// By the name of their global: the symbol, the type of its value and the file.
    by_name: HashMap<&'static str, (SymbolId, TypeId, usize)>,
    /// The generic types of the interfaces, each of them another name of its class.
    interfaces: Vec<u32>,
}

impl Classes {
    /// Finds the classes in `modules` and makes each interface another name of its class.
    pub(crate) fn of(program: &mut Program, modules: &mut [ModuleIr]) -> Self {
        let (mut out, mut bases) = (Self::default(), HashMap::new());
        for (interface, class, module) in CLASSES.into_iter().chain(WEB_CLASSES) {
            let Some(module) = modules.iter().find(|m| m.name == module) else { continue };
            let exported = module.export_symbols.iter().find(|(name, _)| name == class);
            let Some((_, symbol)) = exported else { continue };
            let declared = |c: &ClassIr| c.library.is_none() && c.file == module.file && c.name == class;
            let Some(id) = program.classes.iter().position(declared) else { continue };
            let info = &program.classes[id];
            let global = if module.name == INTL_CLASSES { interface } else { class };
            out.by_name.insert(global, (program.target_of(*symbol), info.value, module.file));
            bases.insert(class, id);
            let instance = info.instance;
            if let Some(generic) = program.library_generics.get(interface) {
                program.types.rename_as(*generic, instance);
                out.interfaces.push(*generic);
            }
        }
        crate::lang_bases::extend(program, modules, &bases);
        out
    }

    /// The static members of the class that `expr`, a global that nothing in the module of `file` declares, names.
    pub(crate) fn statics_of(&self, program: &Program, file: usize, expr: &Expr) -> Option<Vec<Property>> {
        let Expr::Ident(name) = expr else { return None };
        let (_, value, _) = self.by_name.get(&*name.sym).filter(|_| program.symbol_of(file, name).is_none())?;
        program.classes.iter().find(|class| class.value == *value).map(|class| class.statics.clone())
    }

    /// Makes `name`, a global that nothing in the module of `file` declares, the class with that name, and gives the
    /// file of the class.
    pub(crate) fn read(&self, program: &mut Program, file: usize, name: &Ident) -> Option<usize> {
        let (symbol, ty, class_file) = *self.by_name.get(&*name.sym)?;
        program.set_reference(file, name, (symbol, ty));
        Some(class_file)
    }

    /// `new Uint8Array(source)`, when `source` has a length and is not iterable, as a call of the static method that
    /// reads it.
    pub(crate) fn of_length(&self, program: &mut Program, file: usize, new: &NewExpr) -> Option<CallExpr> {
        let args = new.args.clone()?;
        if !self.is_typed_array(program, file, &new.callee) || !takes_length(program, file, &args) {
            return None;
        }
        let prop = MemberProp::Ident(IdentName { sym: FROM_LIKE.into(), span: new.callee.span() });
        // No other node has this place, which the types go by.
        let span = Span { lo: new.span.lo, hi: BytePos(new.span.hi.0 - 1) };
        let member = MemberExpr { span, obj: new.callee.clone(), prop };
        self.call(program, file, (&member, new.span));
        let callee = Callee::Expr(Box::new(Expr::Member(member)));
        Some(CallExpr { span: new.span, ctxt: new.ctxt, callee, args, type_args: None })
    }

    /// Makes `callee`, the `from` of a class of typed arrays, the one for what `args` gives it.
    pub(crate) fn choose_from(&self, program: &mut Program, file: usize, (callee, args): (&mut Expr, &[ExprOrSpread])) {
        let Expr::Member(member) = callee else { return };
        let MemberProp::Ident(name) = &mut member.prop else { return };
        if &*name.sym == FROM && self.is_typed_array(program, file, &member.obj) && takes_length(program, file, args) {
            name.sym = FROM_LIKE.into();
        }
    }

    fn is_typed_array(&self, program: &Program, file: usize, class: &Expr) -> bool {
        let Expr::Ident(name) = class else { return false };
        let is_it = |(_, class, module): &(&str, &str, &str)| *module == TYPED_ARRAYS && *class == &*name.sym;
        self.by_name.contains_key(&*name.sym) && CLASSES.iter().any(is_it) && program.symbol_of(file, name).is_none()
    }

    /// Gives the call at `span` of `member`, a member of one of the classes, the type of the method of the class and its
    /// type arguments: those of the interface may have other type parameters, and more than one signature.
    pub(crate) fn call(&self, program: &mut Program, file: usize, (member, span): (&MemberExpr, Span)) {
        let Some(method) = self.method(program, file, member) else { return };
        let Type::Object { calls, .. } = program.types.get(method) else { return };
        let [signature] = calls.as_slice() else { return };
        let signature = signature.clone();
        let params = signature.type_params.clone();
        let given = program.type_arguments_at(file, span).map(|given| given.arguments.clone());
        let given = given.filter(|given| given.len() == params.len());
        let arguments = given.unwrap_or_else(|| {
            let called = called(program, file, (member, span));
            let taken = |param: &u32| {
                let is_it = |ty: TypeId| matches!(program.types.get(ty), Type::Param(id) if id == param);
                let place = signature.params.iter().position(|own| !own.rest && is_it(own.ty))?;
                called.as_ref()?.params.get(place).filter(|given| !given.rest).map(|given| given.ty)
            };
            let of = |param: &u32| {
                program.types.type_default(*param).or_else(|| taken(param)).unwrap_or(well_known::UNKNOWN)
            };
            params.iter().map(of).collect()
        });
        program.set_type(file, &Expr::Member(member.clone()), method);
        program.set_arguments(file, span, arguments);
    }

    /// The type of the method that `member` names, when what it is read of is one of the classes or an object of one.
    fn method(&self, program: &mut Program, file: usize, member: &MemberExpr) -> Option<TypeId> {
        let MemberProp::Ident(name) = &member.prop else { return None };
        let is_it = |property: &&Property| property.name == *name.sym;
        if let Expr::Ident(object) = &*member.obj
            && let Some((_, value, class_file)) = self.by_name.get(&*object.sym)
            && program.symbol_of(file, object).is_none()
        {
            let class = program.classes.iter().find(|class| class.file == *class_file && class.value == *value)?;
            return class.statics.iter().find(is_it).map(|property| property.ty);
        }
        let object = program.type_of(file, &member.obj)?;
        let object = program.types.without_undefined(object);
        let Type::Instance { generic, .. } = program.types.get(object) else { return None };
        if !self.interfaces.contains(generic) {
            return None;
        }
        let object = program.types.expand(object);
        let Type::Object { properties, .. } = program.types.get(object) else { return None };
        properties.iter().find(is_it).map(|property| property.ty)
    }
}

/// The signature of the interface that the call at `span` of `member` goes through. Where the class has a type parameter
/// of its own, as the `S` of `has<S>(key: S)`, the type there is what the call gives it.
fn called(program: &mut Program, file: usize, (member, span): (&MemberExpr, Span)) -> Option<Signature> {
    let ty = program.type_of(file, &Expr::Member(member.clone()))?;
    let ty = program.types.without_undefined(ty);
    let Type::Object { calls, .. } = program.types.get(ty) else { return None };
    if let [only] = calls.as_slice() {
        Some(only.clone())
    } else {
        calls.get(program.overload_at(file, span)?).cloned()
    }
}

/// Whether the first of `args` has a length and is not iterable.
fn takes_length(program: &mut Program, file: usize, args: &[ExprOrSpread]) -> bool {
    args.first().is_some_and(|first| first.spread.is_none() && has_length_alone(program, file, &first.expr))
}

impl crate::intern::Interner {
    /// Makes the generic type `interface` another name of the class whose instances are `instance`. The class takes the
    /// first type arguments of the interface, and what an iterator of the library has for those that the interface lacks:
    /// `undefined` as the type of its last value and `unknown` as that of what it is sent.
    fn rename_as(&mut self, interface: u32, instance: TypeId) {
        let class = self.generic_with_body(instance).filter(|class| !self.generic_params(*class).is_empty());
        if self.generic_params(interface).is_empty() {
            self.close_body(interface);
        }
        let body = class.map_or(instance, |class| {
            let count = self.generic_params(class).len();
            let params: Vec<u32> = self.generic_params(interface).into_iter().take(count).collect();
            let mut args: Vec<TypeId> = params.into_iter().map(|param| self.intern(Type::Param(param))).collect();
            let given = args.len();
            args.extend(
                [well_known::UNKNOWN, well_known::UNDEFINED, well_known::UNKNOWN].iter().take(count).skip(given),
            );
            self.intern(Type::Instance { generic: class, args })
        });
        self.close_body(interface);
        self.set_generic_body(interface, body);
        self.close_opened(interface);
    }
}
