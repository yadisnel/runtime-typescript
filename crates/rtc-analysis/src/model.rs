//! The functions and classes of a program as the passes see them: every body with code (a module, a function, an
//! arrow, a method, an accessor, a constructor) is a function with an id, in the order of the modules and of the
//! source, and every name resolves to the function, the class or the binding it names.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use rtc_swc::ast::{
    AssignPat, BindingIdent, Class, Expr, Ident, Lit, MemberExpr, MemberProp, Module, ObjectLit, OptChainBase, Pat,
    Prop, PropName, PropOrSpread, Stmt, SuperProp,
};
use rtc_swc::common::{BytePos, Span};
use rtc_types::intern::{Property, Type, TypeId};
use rtc_types::ir::{Program, SymbolId, SymbolKind};

use crate::compat::{Admits, Fits, admits};
use crate::mono::THEN;
use crate::uses::Uses;

/// The index of a function in [`Model::functions`].
pub type FunctionId = usize;

/// The index of a class in [`Program::classes`].
pub type ClassId = usize;

/// A node of the typed IR: an expression, a function, a loop or a declaration, by its file and its span. The
/// annotation tables are ordered by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Node {
    /// The index of its file.
    pub file: usize,
    /// Its span's first byte, as `rtc-swc` numbers them.
    pub lo: u32,
    /// The byte after its span's last one.
    pub hi: u32,
}

impl Node {
    /// The node at `span` of `file`.
    #[must_use]
    pub fn new(file: usize, span: Span) -> Self {
        Self { file, lo: span.lo.0, hi: span.hi.0 }
    }

    /// Where the node is in its file.
    #[must_use]
    pub fn span(self) -> Span {
        Span { lo: BytePos(self.lo), hi: BytePos(self.hi) }
    }
}

/// What a function of the model is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FunctionKind {
    /// The initialization of a module.
    Module,
    /// A function declaration or expression.
    Function,
    /// An arrow.
    Arrow,
    /// A method of a class or of an object literal.
    Method,
    /// A getter.
    Getter,
    /// A setter.
    Setter,
    /// The constructor of a class with the initializers of its fields; a class without a written constructor has
    /// one too.
    Constructor,
}

/// The code of a function.
#[derive(Clone, Copy, Debug)]
pub enum Body<'p> {
    /// The items of a module.
    Module(&'p Module),
    /// The statements of a block.
    Block(&'p [Stmt]),
    /// The expression an arrow returns.
    Expr(&'p Expr),
    /// The constructor of a class.
    Class(&'p Class),
}

/// A parameter of a function.
#[derive(Clone, Copy, Debug)]
pub enum Param<'p> {
    /// A name or a pattern, with its default.
    Pattern(&'p Pat),
    /// A parameter of a constructor that declares a field.
    Field(&'p BindingIdent),
    /// The same, with a default.
    FieldDefault(&'p AssignPat),
}

/// A function of the program.
#[derive(Clone, Debug)]
pub struct FunctionInfo<'p> {
    /// Its node: the function's, the class's for a constructor, the module's for an initialization.
    pub node: Node,
    /// Its name, or an empty one.
    pub name: String,
    /// What it is.
    pub kind: FunctionKind,
    /// The function it is written in.
    pub parent: Option<FunctionId>,
    /// The class it is a member of.
    pub class: Option<ClassId>,
    /// Whether it is a static member.
    pub is_static: bool,
    /// Whether it is `async`.
    pub is_async: bool,
    /// Whether it is a generator.
    pub is_generator: bool,
    /// Its parameters.
    pub params: Vec<Param<'p>>,
    /// Its code.
    pub body: Body<'p>,
    /// The names of its own type parameters.
    pub type_params: Vec<String>,
    /// Its size, in the instructions `contracts/inlining.md` counts.
    pub size: u32,
}

/// A method or an accessor of a class.
#[derive(Clone, Debug)]
pub struct MethodInfo {
    /// Its name; `#name` for a private one, `[Symbol.iterator]` for a well-known symbol.
    pub name: String,
    /// Its function, or none for an abstract one.
    pub function: Option<FunctionId>,
    /// Whether it is a method, a getter or a setter.
    pub kind: FunctionKind,
    /// Whether it is static.
    pub is_static: bool,
}

/// A class of the program with its declaration.
#[derive(Clone, Debug)]
pub struct ClassInfo<'p> {
    /// Its declaration.
    pub ast: &'p Class,
    /// Its name.
    pub name: String,
    /// The index of its file.
    pub file: usize,
    /// The function its declaration is in.
    pub parent: FunctionId,
    /// Its base class.
    pub base: Option<ClassId>,
    /// Its constructor.
    pub constructor: FunctionId,
    /// Its methods and accessors, in declaration order.
    pub methods: Vec<MethodInfo>,
    /// The names of its type parameters.
    pub type_params: Vec<String>,
    /// Whether it is written in a function or in a block, which makes another class each time it runs.
    pub is_local: bool,
}

/// What an expression that is called, or a name, stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    /// A function whose body is known.
    Function(FunctionId),
    /// A class.
    Class(ClassId),
    /// A binding of the program.
    Binding(SymbolId),
    /// The object of a module, by its file.
    Namespace(usize),
    /// A name of the standard library, or declared without a body: its implementation is native.
    Native(String),
}

/// The functions and classes of a program.
#[derive(Debug)]
pub struct Model<'p> {
    /// The checked program.
    pub program: &'p Program,
    /// The functions, by id.
    pub functions: Vec<FunctionInfo<'p>>,
    /// What each function uses, by id.
    pub uses: Vec<Uses<'p>>,
    /// What the initializer of a module binding uses, when evaluating it has no effect: it counts only if the
    /// binding is used.
    pub binding_uses: BTreeMap<SymbolId, Uses<'p>>,
    /// The declaration of each class, by class id.
    pub classes: Vec<Option<ClassInfo<'p>>>,
    /// The initialization function of each module that parsed, by file.
    pub modules: HashMap<usize, FunctionId>,
    pub(crate) by_node: HashMap<Node, FunctionId>,
    pub(crate) by_symbol: HashMap<SymbolId, FunctionId>,
    pub(crate) class_symbols: HashMap<SymbolId, ClassId>,
    /// The class of the object a variable nothing assigns again is declared with.
    pub(crate) made: HashMap<SymbolId, ClassId>,
    /// The variables that nothing assigns again and are declared with an object literal, with its file and the
    /// literal.
    pub(crate) objects: HashMap<SymbolId, (usize, &'p Expr)>,
    pub(crate) by_decl: HashMap<Node, SymbolId>,
    /// The function each binding is declared in.
    pub(crate) owners: HashMap<SymbolId, FunctionId>,
    /// The bindings something assigns to after their declaration.
    pub(crate) assigned: HashSet<SymbolId>,
    /// Those of them whose new value comes from the old one, as in `x += 1`.
    pub(crate) updated: HashSet<SymbolId>,
    pub(crate) known: Known,
}

/// What is found once when something asks for it, after the model is made.
#[derive(Debug, Default)]
pub(crate) struct Known {
    /// The properties of the instances of each class.
    properties: Vec<OnceLock<Vec<Property>>>,
    /// What is known of each type of the program, by its number, as that of a receiver.
    receivers: Vec<OnceLock<Box<Receiver>>>,
    /// What those types say of the types of the properties.
    fits: Fits,
    /// Each class and its ancestors.
    ancestries: Vec<OnceLock<Vec<ClassId>>>,
    /// The classes without a superclass that some class below them overrides a method of, or of another one below.
    overridden: OnceLock<HashSet<ClassId>>,
    /// The functions and the classes that some symbol always holds.
    functions: OnceLock<HashSet<FunctionId>>,
    classes: OnceLock<HashSet<ClassId>>,
}

/// What a type of a receiver admits, and whether the instances of each class asked about are among it.
#[derive(Debug)]
struct Receiver {
    admits: Admits,
    classes: Vec<OnceLock<bool>>,
}

impl Known {
    /// Nothing yet, for a program of `classes` classes and `types` types.
    pub fn of(classes: usize, types: usize) -> Self {
        Self {
            receivers: (0..types).map(|_| OnceLock::new()).collect(),
            properties: (0..classes).map(|_| OnceLock::new()).collect(),
            ancestries: (0..classes).map(|_| OnceLock::new()).collect(),
            ..Self::default()
        }
    }
}

impl<'p> Model<'p> {
    /// The model of `program`.
    #[must_use]
    pub fn new(program: &'p Program) -> Self {
        crate::collect::collect(program)
    }

    /// The properties of the instances of `class`, in their declaration order.
    #[must_use]
    pub fn properties_of(&self, class: ClassId) -> &[Property] {
        let find = || self.program.types.declared_properties(self.program.classes[class].instance);
        self.known.properties[class].get_or_init(find)
    }

    /// Whether a value of the type `ty` of the program may be an instance of `class`.
    #[must_use]
    pub fn admits_instance(&self, ty: TypeId, class: ClassId) -> bool {
        let types = &self.program.types;
        let receiver = self.known.receivers[ty.index() as usize].get_or_init(|| {
            let classes = (0..self.program.classes.len()).map(|_| OnceLock::new()).collect();
            Box::new(Receiver { admits: admits(types, ty), classes })
        });
        let find = || receiver.admits.known_object(types, self.properties_of(class), &self.known.fits);
        *receiver.classes[class].get_or_init(find)
    }

    /// Whether some class of the inheritance tree of `class` overrides a method of another one.
    pub(crate) fn has_overridden(&self, class: ClassId) -> bool {
        let root = |class: ClassId| self.ancestry(class).last().copied();
        let overrides = |info: &ClassInfo<'_>| {
            let mut methods = info.methods.iter().filter(|m| !m.is_static && !m.name.starts_with('#'));
            methods.any(|m| info.base.is_some_and(|base| self.method(base, &m.name, m.kind, false).is_some()))
        };
        let find = || {
            let classes = self.classes.iter().enumerate();
            classes.filter(|(_, info)| info.as_ref().is_some_and(overrides)).filter_map(|(id, _)| root(id)).collect()
        };
        let overridden = self.known.overridden.get_or_init(find);
        root(class).is_some_and(|root| overridden.contains(&root))
    }

    /// Whether some symbol always holds `function`.
    pub(crate) fn has_name(&self, function: FunctionId) -> bool {
        self.known.functions.get_or_init(|| self.by_symbol.values().copied().collect()).contains(&function)
    }

    /// Whether some symbol always stands for `class`.
    pub(crate) fn class_has_name(&self, class: ClassId) -> bool {
        self.known.classes.get_or_init(|| self.class_symbols.values().copied().collect()).contains(&class)
    }

    /// Whether the top level of the module of `file` waits.
    #[must_use]
    pub fn waits_at_top(&self, file: usize) -> bool {
        self.modules.get(&file).is_some_and(|&id| self.functions[id].is_async)
    }

    /// The function declared, or written as an expression, at `node`.
    #[must_use]
    pub fn function_at(&self, node: Node) -> Option<FunctionId> {
        self.by_node.get(&node).copied()
    }

    /// The function a symbol always holds: a declared one, or the literal of a binding nothing assigns again.
    #[must_use]
    pub fn function_of(&self, symbol: SymbolId) -> Option<FunctionId> {
        self.by_symbol.get(&symbol).copied()
    }

    /// The class of the object `symbol` always holds: it is declared with a `new` of the class, and never assigned.
    #[must_use]
    pub fn made_with(&self, symbol: SymbolId) -> Option<ClassId> {
        self.made.get(&symbol).copied()
    }

    /// Whether `symbol` always holds the object of the literal it is declared with.
    #[must_use]
    pub fn is_literal_object(&self, symbol: SymbolId) -> bool {
        self.objects.contains_key(&symbol)
    }

    /// The literal that `symbol` is declared with, and its file, when it always holds the object of one.
    #[must_use]
    pub fn literal_object(&self, symbol: SymbolId) -> Option<(usize, &'p Expr, &'p ObjectLit)> {
        let (file, literal) = *self.objects.get(&symbol)?;
        if let Expr::Object(object) = literal { Some((file, literal, object)) } else { None }
    }

    /// The class `symbol` always stands for: a declared one, or the literal of a binding nothing assigns again.
    #[must_use]
    pub fn class_of(&self, symbol: SymbolId) -> Option<ClassId> {
        self.class_symbols.get(&symbol).copied()
    }

    /// The binding the name at `ident`, a declaration of `file`, declares.
    #[must_use]
    pub fn declared(&self, file: usize, ident: &Ident) -> Option<SymbolId> {
        self.by_decl.get(&Node::new(file, ident.span)).copied()
    }

    /// The symbol of the declaration `ident` of the function `id`: with overloads, the one of the first of them.
    #[must_use]
    pub fn function_symbol(&self, file: usize, ident: &Ident, id: FunctionId) -> Option<SymbolId> {
        let first = || self.by_symbol.iter().filter(|(_, of)| **of == id).map(|(symbol, _)| *symbol).min();
        self.declared(file, ident).or_else(first)
    }

    /// The binding `ident` of `file` reads or writes, imports followed to what they import.
    #[must_use]
    pub fn symbol(&self, file: usize, ident: &Ident) -> Option<SymbolId> {
        self.program.symbol_of(file, ident).map(|symbol| self.resolve(symbol))
    }

    /// `symbol` with its imports followed, as the one id its declaration has.
    pub(crate) fn resolve(&self, symbol: SymbolId) -> SymbolId {
        let mut current = symbol;
        // Imports of imports are chains without cycles; the bound stops a program with errors.
        for _ in 0..self.program.symbols.len() {
            let Some(target) = self.program.symbols[current].target else { break };
            current = target;
        }
        let info = &self.program.symbols[current];
        self.by_decl.get(&Node::new(info.file, info.decl)).copied().unwrap_or(current)
    }

    /// Whether something assigns `symbol` after its declaration.
    #[must_use]
    pub fn is_assigned(&self, symbol: SymbolId) -> bool {
        self.assigned.contains(&symbol)
    }

    /// The function `symbol` belongs to; module bindings belong to the initialization of their module.
    #[must_use]
    pub fn owner(&self, symbol: SymbolId) -> Option<FunctionId> {
        self.owners.get(&symbol).copied()
    }

    /// Whether `symbol` is a binding of a module, which lives as long as its core. A variable of a block at the top of the
    /// module is one of the function that initializes it.
    #[must_use]
    pub fn is_global(&self, symbol: SymbolId) -> bool {
        let is_of_module = self.owner(symbol).is_none_or(|f| self.functions[f].kind == FunctionKind::Module);
        is_of_module && self.program.symbols[symbol].kind != SymbolKind::Local
    }

    /// What `expr`, an expression of `file`, names, when it is a name or a member of a module's object.
    #[must_use]
    pub fn named(&self, file: usize, expr: &Expr) -> Option<Named> {
        match peel(expr) {
            Expr::Ident(ident) => Some(self.named_ident(file, ident)),
            Expr::Member(member) => {
                let Some(Named::Namespace(module)) = self.named(file, &member.obj) else { return None };
                let name = member_name(&member.prop)?;
                self.export(module, &name).map(|symbol| self.named_symbol(symbol))
            }
            _ => None,
        }
    }

    /// What the name `ident` of `file` stands for.
    #[must_use]
    pub fn named_ident(&self, file: usize, ident: &Ident) -> Named {
        match self.program.symbol_of(file, ident) {
            Some(symbol) => self.named_symbol(symbol),
            None => Named::Native(ident.sym.to_string()),
        }
    }

    /// The symbol module `module` exports as `name`, as its declaration has it.
    #[must_use]
    pub fn export(&self, module: usize, name: &str) -> Option<SymbolId> {
        let exports = &self.program.module(module)?.export_symbols;
        exports.iter().find(|(n, _)| n == name).map(|(_, symbol)| self.resolve(*symbol))
    }

    pub(crate) fn named_symbol(&self, symbol: SymbolId) -> Named {
        if let Some(module) = self.program.symbols[symbol].namespace {
            return Named::Namespace(module);
        }
        let symbol = self.resolve(symbol);
        if let Some(function) = self.function_of(symbol) {
            Named::Function(function)
        } else if let Some(class) = self.class_symbols.get(&symbol) {
            Named::Class(*class)
        } else if self.owners.contains_key(&symbol) {
            Named::Binding(symbol)
        } else {
            // Nothing declares the functions that the runtime has.
            Named::Native(self.program.symbols[symbol].name.clone())
        }
    }

    /// The member of arrays or strings that `function` is, when it is one of the language core.
    #[must_use]
    pub fn core_member(&self, function: FunctionId) -> Option<&str> {
        let info = &self.functions[function];
        let is_member = info.class.is_none() && self.program.is_core(info.node.file);
        // The suffix tells apart the functions of one member.
        is_member.then(|| info.name.split('$').next().unwrap_or_default())
    }

    /// The class the code of `id` is a member of.
    #[must_use]
    pub fn class_around(&self, id: FunctionId) -> Option<ClassId> {
        let around = std::iter::successors(Some(id), |f| self.functions[*f].parent);
        around.into_iter().find_map(|f| self.functions[f].class)
    }

    /// Whether the function `id` uses `this`, itself or in an arrow.
    #[must_use]
    pub fn uses_this(&self, id: FunctionId) -> bool {
        let is_arrow_of =
            |f: &FunctionId| self.functions[*f].kind == FunctionKind::Arrow && self.functions[*f].parent == Some(id);
        self.uses[id].uses_this || (id + 1..self.functions.len()).filter(is_arrow_of).any(|f| self.uses_this(f))
    }

    /// The class `class` and its ancestors, the class first.
    #[must_use]
    pub fn ancestry(&self, class: ClassId) -> &[ClassId] {
        self.known.ancestries[class].get_or_init(|| self.find_ancestry(class))
    }

    fn find_ancestry(&self, class: ClassId) -> Vec<ClassId> {
        let mut out = vec![class];
        let mut current = class;
        while let Some(base) = self.program.classes[current].base {
            // A class that extends itself is an error of the program.
            if out.contains(&base) {
                break;
            }
            out.push(base);
            current = base;
        }
        out
    }

    /// The method or accessor `name` of kind `kind` that instances of `class` have: its own or the nearest
    /// ancestor's.
    #[must_use]
    pub fn method(&self, class: ClassId, name: &str, kind: FunctionKind, is_static: bool) -> Option<&MethodInfo> {
        self.ancestry(class).iter().find_map(|c| {
            let info = self.classes[*c].as_ref()?;
            info.methods.iter().find(|m| m.name == name && m.kind == kind && m.is_static == is_static)
        })
    }

    /// Whether the literal `object` of `file` may have a `then` in a program that takes such objects for promises.
    #[must_use]
    pub fn gives_then(&self, file: usize, object: &ObjectLit) -> bool {
        let is_then = |key: &PropName| key_name(self, file, key).is_some_and(|name| name == THEN);
        let has_then = |prop: &PropOrSpread| match prop {
            PropOrSpread::Spread(_) => true,
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::Shorthand(name) => &*name.sym == THEN,
                Prop::KeyValue(prop) => is_then(&prop.key),
                Prop::Method(method) => is_then(&method.key),
                Prop::Getter(getter) => is_then(&getter.key),
                Prop::Setter(_) | Prop::Assign(_) => false,
            },
        };
        self.program.thenables.is_some() && object.props.iter().any(has_then)
    }

    /// Whether the objects of `class` have a `then` in such a program.
    #[must_use]
    pub fn has_then(&self, class: ClassId) -> bool {
        let has_own = |id: ClassId| {
            let Some(info) = &self.classes[id] else { return false };
            info.methods.iter().any(|m| m.name == THEN && !m.is_static)
                || crate::shapes::field_names(self, info).iter().any(|name| name == THEN)
        };
        self.program.thenables.is_some() && self.ancestry(class).iter().copied().any(has_own)
    }

    /// The names the member access `prop` on a value may read: one, or for a computed key the ones of its literal
    /// type.
    #[must_use]
    pub fn member_names(&self, file: usize, prop: &MemberProp) -> Vec<String> {
        match prop {
            MemberProp::Computed(computed) => self.key_names(file, &computed.expr),
            other => member_name(other).into_iter().collect(),
        }
    }

    /// The names a computed key may have: the members of its literal type, or the well-known symbol it reads.
    #[must_use]
    pub fn key_names(&self, file: usize, key: &Expr) -> Vec<String> {
        if let Some(name) = self.symbol_key(file, key) {
            return vec![name];
        }
        match peel(key) {
            Expr::Lit(Lit::Str(text)) => return vec![text.value.to_string_lossy().into_owned()],
            Expr::Lit(Lit::Num(number)) => return vec![rtc_types::number_text(number.value)],
            _ => {}
        }
        let Some(ty) = self.program.type_of(file, key) else { return Vec::new() };
        self.program.types.members(ty).into_iter().filter_map(|member| self.literal_name(member)).collect()
    }

    /// The name of the member that a symbol is the key of: a well-known one, as `[Symbol.iterator]`, or one that a
    /// constant holds.
    #[must_use]
    pub fn symbol_key(&self, file: usize, key: &Expr) -> Option<String> {
        match peel(key) {
            Expr::Ident(name) => self.program.unique_key(file, name).map(str::to_owned),
            Expr::Member(member) => {
                let Expr::Ident(object) = member.obj.as_ref() else { return None };
                let name = (&*object.sym == "Symbol").then(|| member_name(&member.prop))??;
                Some(format!("[Symbol.{name}]"))
            }
            _ => None,
        }
    }

    /// The name that `super.name` writes in `file`.
    #[must_use]
    pub fn super_name(&self, file: usize, prop: &SuperProp) -> Option<String> {
        match prop {
            SuperProp::Ident(name) => Some(name.sym.to_string()),
            SuperProp::Computed(computed) => match peel(&computed.expr) {
                Expr::Lit(Lit::Str(text)) => Some(text.value.to_string_lossy().into_owned()),
                key => self.symbol_key(file, key),
            },
        }
    }

    /// The name that a value of the literal type `ty` is as a key.
    fn literal_name(&self, ty: TypeId) -> Option<String> {
        match self.program.types.get(ty) {
            Type::StringLiteral(text) => Some(text.clone()),
            Type::NumberLiteral(bits) => Some(rtc_types::number_text(f64::from_bits(*bits))),
            Type::EnumMember { value, .. } => self.literal_name(*value),
            _ => None,
        }
    }
}

/// `expr` without its parentheses and the assertions that change only its type.
#[must_use]
pub fn peel(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(e) => peel(&e.expr),
        Expr::TsAs(e) => peel(&e.expr),
        Expr::TsTypeAssertion(e) => peel(&e.expr),
        Expr::TsConstAssertion(e) => peel(&e.expr),
        Expr::TsNonNull(e) => peel(&e.expr),
        Expr::TsSatisfies(e) => peel(&e.expr),
        Expr::TsInstantiation(e) => peel(&e.expr),
        _ => expr,
    }
}

/// The member access a call calls: `o.m(…)`, `o?.m(…)`.
#[must_use]
pub fn callee_member(callee: &Expr) -> Option<&MemberExpr> {
    match peel(callee) {
        Expr::Member(member) => Some(member),
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(member),
            OptChainBase::Call(_) => None,
        },
        _ => None,
    }
}

/// The name a member access writes: `name`, `#name` for a private one, none for a computed one.
#[must_use]
pub fn member_name(prop: &MemberProp) -> Option<String> {
    match prop {
        MemberProp::Ident(name) => Some(name.sym.to_string()),
        MemberProp::PrivateName(name) => Some(format!("#{}", name.name)),
        MemberProp::Computed(computed) => match computed.expr.as_ref() {
            Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
            _ => None,
        },
    }
}

/// The names the key of a pattern may be: one, or for a computed key the ones of its literal type.
#[must_use]
pub fn pattern_names(model: &Model<'_>, file: usize, key: &PropName) -> Vec<String> {
    match key {
        PropName::Computed(computed) => model.key_names(file, &computed.expr),
        key => key_name(model, file, key).into_iter().collect(),
    }
}

/// The name a key of a class or an object literal has, a computed one read through `model`.
#[must_use]
pub fn key_name(model: &Model<'_>, file: usize, key: &PropName) -> Option<String> {
    match key {
        PropName::Ident(name) => Some(name.sym.to_string()),
        PropName::Str(text) => Some(text.value.to_string_lossy().into_owned()),
        PropName::Num(number) => Some(rtc_types::number_text(number.value)),
        PropName::BigInt(number) => Some(number.value.to_string()),
        PropName::Computed(computed) => model.key_names(file, &computed.expr).into_iter().next(),
    }
}
