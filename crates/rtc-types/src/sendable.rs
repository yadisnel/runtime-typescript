//! `core::not-sendable` (030 FR-003, FR-006): what goes to another core is copied, so the function that `submitTo` and
//! `mapCores` of `rt:core` run there captures only values with a copy, and so are its result and the messages of a
//! `channel`. A function, a promise, a symbol, a weak reference and what belongs to one core have none.
//!
//! The variables at the top level of a module are not captured: each core has its own.

use std::collections::HashMap;

use rtc_swc::ast::{CallExpr, Callee, Class, Expr, Function, Ident, Module};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, SymbolKind};
use crate::codes;
use crate::intern::{Access, Place, Property, Type, TypeId, is_signature_key, well_known};
use crate::modules::ModuleInfo;
use crate::walk::{Visit, walk_class, walk_expr, walk_function};

/// How the names of the modules of `rt:core` start.
const CORE: &str = "rt:core/";
/// The functions of `rt:core` whose last argument runs on another core.
const RUNNERS: [&str; 2] = ["submitTo", "mapCores"];
/// The one that only sends values.
const CHANNEL: &str = "channel";
/// The modules whose classes have what belongs to one core: its waits, its timers, its sockets and its files.
const OF_ONE_CORE: [&str; 6] = ["rt:core/", "rt:sync/", "rt:timer/", "rt:net/", "rt:http/", "rt:fs/"];
/// The interfaces of the library that are copied with what they hold.
const COPIED: [&str; 4] = ["Map", "Set", "ReadonlyMap", "ReadonlySet"];
/// Those that hold bytes or a time.
const PLAIN: [&str; 17] = [
    "Date",
    "RegExp",
    "ArrayBuffer",
    "DataView",
    "Int8Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "Int16Array",
    "Uint16Array",
    "Int32Array",
    "Uint32Array",
    "Float16Array",
    "Float32Array",
    "Float64Array",
    "BigInt64Array",
    "BigUint64Array",
    "Error",
];
/// The field with the function that orders a structure of `rt:collections`, and how the names of its modules start. It goes
/// to the other core with the structure, as the function of the call does.
const ORDER: (&str, &str) = ("rt:collections/", "order");
/// The module of the type that says that a value has a copy, and its name.
const PROTOCOL: (&str, &str) = ("rt:core/sendable.ts", "Sendable");
/// How deep the types of a value may nest: a generic type that names itself with other arguments never ends.
const MAX_DEPTH: usize = 32;

/// A call that sends something to other cores.
struct Sending<'a> {
    call: &'a CallExpr,
    name: String,
}

/// What a look at a type keeps.
struct Look {
    /// The interfaces of the library that have a copy, by name.
    interfaces: HashMap<String, u32>,
    /// The types that the one it looks at is a part of.
    inside: Vec<TypeId>,
}

/// The calls of a module that may send, with the name each one calls.
#[derive(Default)]
struct Calls<'a>(Vec<(&'a CallExpr, &'a Ident)>);

impl<'a> Visit<'a> for Calls<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr
            && let Callee::Expr(callee) = &call.callee
            && let Expr::Ident(name) = crate::flow::unparenthesized(callee)
        {
            self.0.push((call, name));
        }
        walk_expr(self, expr);
    }
}

/// The names that a function reads, and where it reads the `this` around it.
#[derive(Default)]
struct Reads<'a> {
    names: Vec<(&'a Ident, &'a Expr)>,
    this: Option<&'a Expr>,
    /// How many functions with a `this` of their own are open.
    own_this: usize,
}

impl<'a> Visit<'a> for Reads<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(name) => self.names.push((name, expr)),
            Expr::This(_) if self.own_this == 0 => self.this = self.this.or(Some(expr)),
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn function(&mut self, function: &'a Function) {
        self.own_this += 1;
        walk_function(self, function);
        self.own_this -= 1;
    }

    fn class(&mut self, class: &'a Class) {
        self.own_this += 1;
        walk_class(self, class);
        self.own_this -= 1;
    }
}

impl Checker {
    /// Reports what the calls of `module` send to other cores and has no copy. The module is checked already.
    pub(crate) fn check_sent_values(&mut self, module: &Module) {
        let is_core = |module: &ModuleInfo| module.name.starts_with(CORE);
        // `rt:core` sends what its callers were asked about.
        if !self.modules.iter().any(is_core) || is_core(&self.modules[self.file]) {
            return;
        }
        let names = COPIED.iter().chain(&PLAIN).copied();
        let mut look = Look { interfaces: crate::interfaces_of(self, names), inside: Vec::new() };
        let mut calls = Calls::default();
        module.body.iter().for_each(|item| calls.item(item));
        for (call, name) in calls.0 {
            let Some(name) = self.sender(name) else { continue };
            self.check_sending(&Sending { call, name }, &mut look);
        }
    }

    /// The name in `rt:core` of the function that `name` calls, when it is one that sends.
    fn sender(&self, name: &Ident) -> Option<String> {
        let index = self.ir.reference_at(self.file, name.span)?;
        let symbol = &self.symbols[self.symbols[index].alias.unwrap_or(index)];
        let sends = RUNNERS.contains(&symbol.name.as_str()) || symbol.name == CHANNEL;
        let is_core = self.modules.get(symbol.file).is_some_and(|module| module.name.starts_with(CORE));
        (sends && is_core).then(|| symbol.name.clone())
    }

    fn check_sending(&mut self, sending: &Sending<'_>, look: &mut Look) {
        let given = self.ir.type_arguments_of(self.file, sending.call.span).and_then(|given| given.arguments.first());
        if let Some(ty) = given.copied()
            && !self.is_sendable(ty, look)
        {
            let what = if sending.name == CHANNEL { "The messages of the channel" } else { "The result" };
            let shown = self.types.display(ty);
            let message = format!("{what} cannot go to another core: the type is '{shown}'.");
            self.report(codes::NOT_SENDABLE, sending.call.span, message);
        }
        if RUNNERS.contains(&sending.name.as_str())
            && let Some(run) = sending.call.args.last()
        {
            self.check_sent_function(crate::flow::unparenthesized(&run.expr), look);
        }
    }

    /// Reports what `run`, which runs on another core, takes there without a copy.
    fn check_sent_function(&mut self, run: &Expr, look: &mut Look) {
        let mut reads = Reads::default();
        match run {
            Expr::Arrow(_) => walk_expr(&mut reads, run),
            Expr::Fn(function) => reads.function(&function.function),
            Expr::Ident(name) if self.is_of_each_core(name) => {}
            _ => {
                let message = "What this function captures is not known here.".to_owned();
                self.report(codes::NOT_SENDABLE, run.span(), message);
            }
        }
        let mut told = Vec::new();
        for (name, read) in reads.names {
            let Some(index) = self.captured(name, run.span()) else { continue };
            let Some(ty) = self.ir.type_of(self.file, read).filter(|_| !told.contains(&index)) else { continue };
            if self.symbols[index].kind == SymbolKind::Class || !self.is_sendable(ty, look) {
                told.push(index);
                self.report_capture(name.span, &name.sym, ty);
            }
        }
        if let Some(this) = reads.this
            && let Some(ty) = self.ir.type_of(self.file, this)
            && !self.is_sendable(ty, look)
        {
            self.report_capture(this.span(), "this", ty);
        }
    }

    fn report_capture(&mut self, at: Span, name: &str, ty: TypeId) {
        let message = format!("'{name}' cannot go to another core: its type is '{}'.", self.types.display(ty));
        self.report(codes::NOT_SENDABLE, at, message);
    }

    /// Whether `name` is declared at the top level of a module, so that every core has its own.
    fn is_of_each_core(&self, name: &Ident) -> bool {
        self.ir.reference_at(self.file, name.span).is_some_and(|index| {
            let symbol = &self.symbols[index];
            symbol.depth <= 1 || symbol.alias.is_some()
        })
    }

    /// The variable that `name` reads, when a function around the one at `inside` declares it.
    fn captured(&self, name: &Ident, inside: Span) -> Option<usize> {
        let index = self.ir.reference_at(self.file, name.span)?;
        let decl = self.symbols[index].decl;
        let is_own = inside.lo <= decl.lo && decl.hi <= inside.hi;
        (!is_own && !self.is_of_each_core(name)).then_some(index)
    }

    /// Whether the values of type `ty` have a copy.
    fn is_sendable(&mut self, ty: TypeId, look: &mut Look) -> bool {
        if look.inside.contains(&ty) {
            return true;
        }
        if look.inside.len() > MAX_DEPTH {
            return false;
        }
        look.inside.push(ty);
        let sendable = self.has_copy(ty, look);
        look.inside.pop();
        sendable
    }

    fn has_copy(&mut self, ty: TypeId, look: &mut Look) -> bool {
        if PLAIN.iter().any(|name| self.library_type(name) == Some(ty)) {
            return true;
        }
        if let Some((name, given)) = self.types.interface_among(&look.interfaces, ty) {
            let (copied, plain) = (COPIED.contains(&name), PLAIN.contains(&name));
            if plain || copied {
                return plain || given.iter().all(|part| self.is_sendable(*part, look));
            }
        }
        let opened = self.opened(ty);
        let ty = self.types.expand(opened);
        match self.types.get(ty).clone() {
            Type::Unknown
            | Type::NonPrimitive
            | Type::Symbol
            | Type::Class(_)
            | Type::Utility { .. }
            | Type::Instance { .. } => false,
            Type::Union(parts) | Type::Intersection(parts) => parts.iter().all(|part| self.is_sendable(*part, look)),
            Type::Array { element, .. } => self.is_sendable(element, look),
            Type::Tuple { elements, .. } => elements.iter().all(|part| self.is_sendable(*part, look)),
            Type::Object { properties, calls } => {
                calls.is_empty()
                    && !properties.iter().any(|property| self.is_of_one_core(property))
                    && properties
                        .iter()
                        .filter(|property| property.place == Place::Own && !is_signature_key(&property.name))
                        .all(|property| self.is_order(property) || self.is_sendable(property.ty, look))
            }
            Type::Param(param) => {
                let limit = self.types.constraint(param);
                limit.is_some_and(|limit| self.is_sendable_itself(limit) || self.is_sendable(limit, look))
            }
            _ => ty != well_known::UNKNOWN,
        }
    }

    /// Whether `ty` is the `Sendable` of `rt:core`, which a type parameter names as its constraint.
    fn is_sendable_itself(&mut self, ty: TypeId) -> bool {
        let module = self.modules.iter().position(|module| module.name == PROTOCOL.0);
        let declared = module.and_then(|module| self.exported(module, PROTOCOL.1, 0)?.ty);
        // It names itself, so it may be here by its name and there as what it stands for.
        declared.is_some_and(|declared| self.types.expand(declared) == self.types.expand(ty))
    }

    /// Whether `property` is one that only a class of what belongs to one core has.
    fn is_of_one_core(&self, property: &Property) -> bool {
        OF_ONE_CORE.iter().any(|start| self.is_hidden_in(property, start))
    }

    /// Whether `property` is the function that orders a structure of `rt:collections`.
    fn is_order(&self, property: &Property) -> bool {
        property.name == ORDER.1 && self.is_hidden_in(property, ORDER.0)
    }

    /// Whether `property` is a private or protected one of a class of a module whose name starts with `start`.
    fn is_hidden_in(&self, property: &Property, start: &str) -> bool {
        let (Access::Private(class) | Access::Protected(class)) = property.access else { return false };
        let file = self.classes[class as usize].file;
        self.modules.get(file).is_some_and(|module| module.name.starts_with(start))
    }
}
