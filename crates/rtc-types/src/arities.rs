//! The `length` and the `name` of a function, which its declaration tells. The program has to say which function it is: by
//! its name, by a constant that holds it, or as a method of a class that no subclass writes with other parameters. A
//! value of a function type may hold any other one, and reading them there is an error (`strict::function-constant`).

use std::collections::HashMap;

use rtc_swc::ast::{
    Class, ClassExpr, ClassMember, Constructor, Decl, DefaultDecl, Expr, Function, Lit, MemberExpr, MemberProp, Module,
    ModuleDecl, ModuleItem, Number, ObjectPat, ObjectPatProp, ParamOrTsParamProp, Pat, TsParamPropParam, VarDecl,
    VarDeclKind,
};
use rtc_swc::common::{DUMMY_SP, Span, Spanned};
use rtc_syntax::walk_mut::change_expressions;

use crate::classes::prop_name;
use crate::global_object::text;
use crate::intern::{Interner, Type, TypeId, is_construct_key, well_known};
use crate::ir::{ModuleIr, Program};
use crate::strict_rules::{Rules, assigned_member, strip};
use crate::walk::{Visit, walk_constructor, walk_decl, walk_expr, walk_item, walk_module};

/// How many constants may hold a function one after the other.
const HOPS: usize = 16;

/// The name of what `export default` has without one.
const DEFAULT: &str = "default";

/// The classes and the functions of the global scope that a program reads by their names, each with its `length`.
const GLOBALS: [(&str, usize); 45] = [
    ("AggregateError", 2),
    ("Array", 1),
    ("ArrayBuffer", 1),
    ("BigInt", 1),
    ("BigInt64Array", 3),
    ("BigUint64Array", 3),
    ("Boolean", 1),
    ("DataView", 1),
    ("Date", 7),
    ("Error", 1),
    ("EvalError", 1),
    ("FinalizationRegistry", 1),
    ("Float16Array", 3),
    ("Float32Array", 3),
    ("Float64Array", 3),
    ("Function", 1),
    ("Int16Array", 3),
    ("Int32Array", 3),
    ("Int8Array", 3),
    ("Iterator", 0),
    ("Map", 0),
    ("Number", 1),
    ("Object", 1),
    ("Promise", 1),
    ("Proxy", 2),
    ("RangeError", 1),
    ("ReferenceError", 1),
    ("RegExp", 2),
    ("Set", 0),
    ("String", 1),
    ("Symbol", 0),
    ("SyntaxError", 1),
    ("TypeError", 1),
    ("URIError", 1),
    ("Uint16Array", 3),
    ("Uint32Array", 3),
    ("Uint8Array", 3),
    ("Uint8ClampedArray", 3),
    ("WeakMap", 0),
    ("WeakRef", 1),
    ("WeakSet", 0),
    ("isFinite", 1),
    ("isNaN", 1),
    ("parseFloat", 1),
    ("parseInt", 2),
];

/// What the global `name` says of itself.
fn of_global(name: &str) -> Option<Told> {
    let (_, length) = GLOBALS.iter().find(|(known, _)| *known == name)?;
    Some(Told { name: name.to_owned(), length: *length })
}

/// What a function says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    name: String,
    length: usize,
}

impl Told {
    /// The same function held by `name`, which gives its name to one that has none.
    fn called(self, name: &str) -> Self {
        if self.name.is_empty() { Self { name: name.to_owned(), ..self } } else { self }
    }
}

/// What a constant holds.
#[derive(Clone, Copy)]
enum Held<'a> {
    Value(&'a Expr),
    /// The property that a pattern with this key takes out of a value.
    Part(&'a Expr, &'a str),
}

/// The functions of a program by where they are declared.
#[derive(Default)]
pub(crate) struct Functions<'a> {
    /// By the file and the span of the name.
    named: HashMap<(usize, Span), Told>,
    constants: HashMap<(usize, Span), Held<'a>>,
    /// The methods, by the class, the name and whether they are static.
    methods: HashMap<(usize, String, bool), usize>,
    constructors: HashMap<usize, usize>,
    /// What the read-only fields that no constructor assigns hold, with its file, by the same as the methods.
    fields: HashMap<(usize, String, bool), (usize, &'a Expr)>,
    /// What a file exports by default without a name.
    defaults: HashMap<usize, Told>,
}

struct Walk<'a, 'p> {
    program: &'p Program,
    file: usize,
    found: Functions<'a>,
}

impl<'a> Visit<'a> for Walk<'a, '_> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item {
            match &export.decl {
                DefaultDecl::Fn(function) => {
                    if let Some(name) = &function.ident {
                        self.function(name.span, &name.sym, &function.function);
                    } else if function.function.body.is_some() {
                        self.by_default(length(&function.function));
                    }
                }
                DefaultDecl::Class(class) => {
                    let id = self.of_class(class_place(class), &class.class);
                    if let Some(id) = id.filter(|_| class.ident.is_none()) {
                        self.by_default(self.found.constructors.get(&id).copied().unwrap_or_default());
                    }
                }
                DefaultDecl::TsInterfaceDecl(_) => {}
            }
        }
        walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Fn(function) => self.function(function.ident.span, &function.ident.sym, &function.function),
            Decl::Class(class) => {
                self.of_class(class.ident.span, &class.class);
            }
            Decl::Var(var) if var.kind == VarDeclKind::Const => self.constants_of(var),
            _ => {}
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Class(class) = expr {
            self.of_class(class_place(class), &class.class);
        }
        walk_expr(self, expr);
    }
}

/// Where a class that may have no name is declared.
fn class_place(class: &ClassExpr) -> Span {
    class.ident.as_ref().map_or(class.class.span, |name| name.span)
}

/// The members that a constructor assigns.
struct Assigned(Vec<String>);

impl<'a> Visit<'a> for Assigned {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Assign(assign) = expr
            && let Some(MemberExpr { prop: MemberProp::Ident(name), .. }) = assigned_member(&assign.left)
        {
            self.0.push(name.sym.to_string());
        }
        walk_expr(self, expr);
    }
}

fn assigned(constructor: &Constructor) -> Vec<String> {
    let mut found = Assigned(Vec::new());
    walk_constructor(&mut found, constructor);
    found.0
}

impl<'a> Walk<'a, '_> {
    fn by_default(&mut self, length: usize) {
        self.found.defaults.insert(self.file, Told { name: DEFAULT.to_owned(), length });
    }

    fn function(&mut self, at: Span, name: &str, function: &Function) {
        // Only the implementation of several signatures has a body.
        if function.body.is_some() {
            self.found.named.insert((self.file, at), Told { name: name.to_owned(), length: length(function) });
        }
    }

    fn constants_of(&mut self, var: &'a VarDecl) {
        for declared in &var.decls {
            let Some(value) = declared.init.as_deref() else { continue };
            match &declared.name {
                Pat::Ident(name) => {
                    self.found.constants.insert((self.file, name.id.span), Held::Value(value));
                }
                Pat::Object(pattern) => self.parts(pattern, value),
                _ => {}
            }
        }
    }

    fn parts(&mut self, pattern: &'a ObjectPat, value: &'a Expr) {
        for prop in &pattern.props {
            let (at, key) = match prop {
                ObjectPatProp::Assign(assign) if assign.value.is_none() => (assign.key.span, &*assign.key.sym),
                ObjectPatProp::KeyValue(pair) => match (&pair.key, pair.value.as_ref()) {
                    (rtc_swc::ast::PropName::Ident(key), Pat::Ident(name)) => (name.id.span, &*key.sym),
                    _ => continue,
                },
                _ => continue,
            };
            self.found.constants.insert((self.file, at), Held::Part(value, key));
        }
    }

    /// Notes the functions of `class`, declared at `at`, and gives its place in the program.
    fn of_class(&mut self, at: Span, class: &'a Class) -> Option<usize> {
        let id = class_at(self.program, (self.file, at))?;
        let mut changed = Vec::new();
        for member in &class.body {
            match member {
                ClassMember::Method(method) if method.function.body.is_some() || method.is_abstract => {
                    if let Some(name) = prop_name(&method.key) {
                        self.found.methods.insert((id, name, method.is_static), length(&method.function));
                    }
                }
                ClassMember::Constructor(constructor) if constructor.body.is_some() => {
                    let plain = constructor.params.iter().take_while(|param| match param {
                        ParamOrTsParamProp::Param(param) => is_plain(&param.pat),
                        ParamOrTsParamProp::TsParamProp(prop) => matches!(prop.param, TsParamPropParam::Ident(_)),
                    });
                    self.found.constructors.insert(id, plain.count());
                    changed.extend(assigned(constructor));
                }
                ClassMember::ClassProp(field) if field.readonly => {
                    if let (Some(name), Some(value)) = (prop_name(&field.key), field.value.as_deref()) {
                        self.found.fields.insert((id, name, field.is_static), (self.file, value));
                    }
                }
                _ => {}
            }
        }
        for name in changed {
            self.found.fields.remove(&(id, name, false));
        }
        Some(id)
    }
}

/// The class of the program declared at `at`.
fn class_at(program: &Program, at: (usize, Span)) -> Option<usize> {
    program.classes.iter().position(|class| class.library.is_none() && (class.file, class.decl) == at)
}

/// Whether a parameter counts for `length`: those before the first with a default and the rest one do.
fn is_plain(pat: &Pat) -> bool {
    !matches!(pat, Pat::Assign(_) | Pat::Rest(_))
}

fn length(function: &Function) -> usize {
    function.params.iter().take_while(|param| is_plain(&param.pat)).count()
}

impl<'a> Functions<'a> {
    pub(crate) fn of(program: &Program, modules: impl Iterator<Item = (usize, &'a Module)>) -> Self {
        let mut walk = Walk { program, file: 0, found: Self::default() };
        for (file, module) in modules {
            walk.file = file;
            walk_module(&mut walk, module);
        }
        walk.found
    }

    /// The function that `expr`, of the module of `file`, always is.
    fn told(&self, (program, types): (&Program, &mut Interner), file: usize, expr: &Expr, hops: usize) -> Option<Told> {
        match strip(expr) {
            Expr::Ident(name) => {
                let Some(symbol) = program.symbol_of(file, name) else { return of_global(&name.sym) };
                let symbol = &program.symbols[program.target_of(symbol)];
                if symbol.decl == DUMMY_SP {
                    return self.defaults.get(&symbol.file).cloned();
                }
                let at = (symbol.file, symbol.decl);
                if let Some(told) = self.named.get(&at) {
                    return Some(told.clone());
                }
                if let Some(id) = class_at(program, at) {
                    return Some(self.class(id, program.classes[id].name.clone()));
                }
                let hops = hops.checked_sub(1)?;
                match *self.constants.get(&at)? {
                    Held::Value(value) => {
                        self.told((program, types), symbol.file, value, hops).map(|told| told.called(&symbol.name))
                    }
                    Held::Part(object, key) => self.method((program, types), (symbol.file, hops), object, key),
                }
            }
            Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) => {
                self.method((program, types), (file, hops), obj, &name.sym)
            }
            Expr::Fn(function) => {
                let name = function.ident.as_ref().map_or_else(String::new, |name| name.sym.to_string());
                Some(Told { name, length: length(&function.function) })
            }
            Expr::Arrow(arrow) => {
                Some(Told { name: String::new(), length: arrow.params.iter().take_while(|pat| is_plain(pat)).count() })
            }
            Expr::TsInstantiation(inner) => self.told((program, types), file, &inner.expr, hops),
            Expr::Class(class) => {
                let id = class_at(program, (file, class_place(class)))?;
                Some(self.class(id, class.ident.as_ref().map_or_else(String::new, |name| name.sym.to_string())))
            }
            _ => None,
        }
    }

    fn class(&self, id: usize, name: String) -> Told {
        Told { name, length: self.constructors.get(&id).copied().unwrap_or_default() }
    }

    /// The method `name` of `object`, or the function that its field `name` always holds, when every class that it may be
    /// of has it with as many parameters.
    fn method(
        &self,
        (program, types): (&Program, &mut Interner),
        (file, hops): (usize, usize),
        object: &Expr,
        name: &str,
    ) -> Option<Told> {
        let ty = program.type_of(file, object)?;
        let (class, is_static) = match program.class_held(types, ty) {
            Some(class) => (class, true),
            None => (class_of(program, types, ty)?, false),
        };
        let key = |class: usize| (class, name.to_owned(), is_static);
        let has = |class: &usize| self.methods.contains_key(&key(*class)) || self.fields.contains_key(&key(*class));
        let of = std::iter::successors(Some(class), |class| program.classes[*class].base).find(has)?;
        let length = self.methods.get(&key(of)).copied();
        let is_other =
            |id: usize| id != class && program.derives(id, class) && self.is_other(program, id, name, length);
        // The name of a class says which one it is, and any other value may be of a subclass.
        let is_named = matches!(strip(object), Expr::Ident(held) if held.sym == *program.classes[class].name);
        if !(is_static && is_named) && (0..program.classes.len()).any(is_other) {
            return None;
        }
        if let Some(length) = length {
            return Some(Told { name: name.to_owned(), length });
        }
        let (file, value) = *self.fields.get(&key(of))?;
        self.told((program, types), file, value, hops.checked_sub(1)?).map(|told| told.called(name))
    }

    /// Whether class `id` has a member `name` of its own that is no method with `length` parameters.
    fn is_other(&self, program: &Program, id: usize, name: &str, length: Option<usize>) -> bool {
        let own = &program.classes[id].own;
        [(&own.instance, false), (&own.statics, true)].into_iter().any(|(names, is_static)| {
            let own = self.methods.get(&(id, name.to_owned(), is_static)).copied();
            names.iter().any(|own| own == name) && (own.is_none() || own != length)
        })
    }
}

/// The class of the instances of type `ty`: one of the program, or the one that `std/` has for an interface of the
/// library.
fn class_of(program: &Program, types: &Interner, ty: TypeId) -> Option<usize> {
    if let Some((interface, _)) = program.library_interface_in(types, ty) {
        return program.classes.iter().position(|class| class.name == interface && program.is_core(class.file));
    }
    let generic = |ty: TypeId| types.reference_of(ty).map(|(generic, _)| generic);
    let own = generic(ty);
    program.classes.iter().position(|class| class.instance == ty || own.is_some() && generic(class.instance) == own)
}

/// Whether `member` reads the `length` or the `name` of a function, which has no property with that name.
fn asked<'m>(program: &Program, types: &mut Interner, file: usize, member: &'m MemberExpr) -> Option<&'m str> {
    let MemberProp::Ident(name) = &member.prop else { return None };
    let name = Some(&*name.sym).filter(|name| matches!(*name, "length" | "name"))?;
    let object = program.type_of(file, &member.obj)?;
    if let Some(class) = program.class_held(types, object) {
        return program.classes[class].statics.iter().all(|property| property.name != name).then_some(name);
    }
    is_function_without(types, object, name).then_some(name)
}

/// Whether every value of type `ty` is a function without a property `name`.
fn is_function_without(types: &mut Interner, ty: TypeId, name: &str) -> bool {
    let ty = types.expand(ty);
    match types.get(ty).clone() {
        Type::Object { calls, properties } => {
            let is_function = !calls.is_empty() || properties.iter().any(|property| is_construct_key(&property.name));
            is_function && properties.iter().all(|property| property.name != name)
        }
        Type::Union(members) => members.into_iter().all(|member| is_function_without(types, member, name)),
        _ => false,
    }
}

/// Whether `expr` is `new.target`, which only runs tell.
fn is_new_target(expr: &Expr) -> bool {
    matches!(strip(expr), Expr::MetaProp(_))
}

/// Reports `member` when it reads the `length` or the `name` of a function that the program does not say which one is.
pub(crate) fn rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    if is_new_target(&member.obj) {
        return;
    }
    let (program, file) = (rules.program, rules.file);
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let Some(name) = asked(program, types, file, member) else { return };
    let functions = rules
        .functions_told
        .get_or_init(|| Functions::of(program, program.modules.iter().map(|module| (module.file, &module.ast))));
    if functions.told((program, types), file, &member.obj, HOPS).is_none() {
        let message = format!("a value of a function type does not say the '{name}' of the function it holds");
        rules.emit_at("strict::function-constant", member.span, message, "any function of this type".to_owned());
    }
}

/// The value of each `length` and each `name` of a function that `program` reads, by the file and the span of the member.
pub(crate) fn constants(program: &Program) -> HashMap<(usize, Span), Expr> {
    let mut out = HashMap::new();
    let mut functions = None;
    let mut types = program.types.clone();
    for module in &program.modules {
        let mut reads = Reads(Vec::new());
        walk_module(&mut reads, &module.ast);
        for member in reads.0 {
            let Some(name) = asked(program, &mut types, module.file, member) else { continue };
            let functions = functions.get_or_insert_with(|| {
                Functions::of(program, program.modules.iter().map(|module| (module.file, &module.ast)))
            });
            let Some(told) = functions.told((program, &mut types), module.file, &member.obj, HOPS) else { continue };
            let value = if name == "name" {
                text(&told.name, member.span)
            } else {
                let value = f64::from(u32::try_from(told.length).unwrap_or(u32::MAX));
                Expr::Lit(Lit::Num(Number { span: member.span, value, raw: None }))
            };
            out.insert((module.file, member.span), value);
        }
    }
    out
}

/// The members of a module that may be the `length` or the `name` of a function.
struct Reads<'a>(Vec<&'a MemberExpr>);

impl<'a> Visit<'a> for Reads<'a> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Member(member) = expr
            && matches!(&member.prop, MemberProp::Ident(name) if matches!(&*name.sym, "length" | "name"))
        {
            self.0.push(member);
        }
        walk_expr(self, expr);
    }
}

/// Puts the `values` that [`constants`] found in `modules`. What gives the object of a method runs before.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr], values: &HashMap<(usize, Span), Expr>) {
    if values.is_empty() {
        return;
    }
    for module in modules {
        let file = module.file;
        change_expressions(&mut module.ast, &mut |expr| {
            let Expr::Member(member) = &*expr else { return };
            let Some(value) = values.get(&(file, member.span)) else { return };
            let ty = if matches!(value, Expr::Lit(Lit::Num(_))) { well_known::NUMBER } else { well_known::STRING };
            program.set_type(file, value, ty);
            let object = match strip(&member.obj) {
                Expr::Member(method) if !matches!(strip(&method.obj), Expr::Ident(_) | Expr::This(_)) => {
                    Some(method.obj.clone())
                }
                _ => None,
            };
            let Some(object) = object else {
                *expr = value.clone();
                return;
            };
            let exprs = vec![object, Box::new(value.clone())];
            let both = Expr::Seq(rtc_swc::ast::SeqExpr { span: member.span(), exprs });
            program.set_type(file, &both, ty);
            *expr = both;
        });
    }
}
