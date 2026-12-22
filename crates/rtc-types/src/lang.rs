//! The members of the language core that `std/lang/` has in TypeScript (019 FR-017). Their modules join a program that
//! may use one of them, and when it has no errors each call of a member becomes a call of the member's function, with
//! the receiver as its first argument: what reads the program after the checker finds nothing but declared functions.

use std::collections::HashMap;

use rtc_swc::ast::{
    BinaryOp, CallExpr, Callee, Decl, Expr, ExprOrSpread, Function, Ident, Lit, MemberExpr, MemberProp, Module,
    ModuleDecl, ModuleItem, Number, OptChainBase, OptChainExpr, Pat, ReturnStmt, Stmt, TsEntityName, TsType, UnaryOp,
};
use rtc_swc::common::Span;
use rtc_syntax::walk_mut::change_expressions;

use crate::File;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::{Program, SymbolId};

/// The folder of the modules, which no file of a project can be in.
const FOLDER: &str = "rt:lang/";

/// The name and the text of each module, and the global whose members it has.
const MODULES: [(&str, &str, Option<&str>); 5] = [
    ("rt:lang/array.ts", include_str!("../../../std/lang/array.ts"), Some("Array")),
    ("rt:lang/string.ts", include_str!("../../../std/lang/string.ts"), Some("String")),
    ("rt:lang/math.ts", include_str!("../../../std/lang/math.ts"), Some("Math")),
    ("rt:lang/number.ts", include_str!("../../../std/lang/number.ts"), Some("Number")),
    ("rt:lang/native.ts", include_str!("../../../std/lang/native.ts"), None),
];

/// The type parameter of a function of `std/lang/` that takes the type of the elements of what a call gives.
const MADE: &str = "Made";

/// The parameter of a function of `std/lang/` that takes the receiver of its member.
const RECEIVER: &str = "self";

/// Whether `name` is the name of a module of the language core.
pub(crate) fn is_core(name: &str) -> bool {
    name.starts_with(FOLDER)
}

/// The text of the module `name` of the language core or of the error classes, which a program has without a file.
#[must_use]
pub fn text_of(name: &str) -> &'static str {
    MODULES.iter().find(|(module, ..)| *module == name).map_or(crate::ERRORS, |(_, text, _)| text)
}

/// The modules that join a program of `files`: none when it writes no name of a member.
pub(crate) fn modules_for(files: &[File<'_>]) -> Vec<File<'static>> {
    let is_used = files.iter().any(|file| member_names().iter().any(|name| file.text.contains(name.as_str())));
    let modules = MODULES.iter().filter(|_| is_used);
    modules.map(|(name, text, _)| File { name, text }).collect()
}

/// `.at`, `.map`…: the members as a program writes them.
fn member_names() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let modules = MODULES.iter().filter(|(.., global)| global.is_some());
        let mut names: Vec<String> = modules.flat_map(|(_, text, _)| exported_names(text)).collect();
        names.sort_unstable();
        names.dedup();
        names
    })
}

fn exported_names(text: &'static str) -> impl Iterator<Item = String> {
    let written = text.lines().filter_map(|line| line.strip_prefix("export "));
    let written = written.filter_map(|line| line.strip_prefix("function ").or_else(|| line.strip_prefix("const ")));
    let names = written.filter_map(|line| line.split(['<', '(', '$', ' ']).next());
    names.map(|name| format!(".{name}"))
}

/// The modules the import of each module leads to, by its specifier; `first` is the file of the first module.
pub(crate) fn imports(first: usize) -> HashMap<String, usize> {
    let names = MODULES.iter().enumerate();
    names.map(|(i, (name, ..))| (name.replacen(FOLDER, "./", 1), first + i)).collect()
}

/// A member: its function, and what each type parameter takes when a call does not say it.
struct Member {
    symbol: SymbolId,
    ty: TypeId,
    file: usize,
    parameters: Vec<Parameter>,
    /// The native function it only calls, with its own parameters.
    forwards: Option<Native>,
}

/// A function of `std/lang/native.ts`, with how many parameters it has.
struct Native {
    symbol: SymbolId,
    ty: TypeId,
    file: usize,
    parameters: usize,
}

/// A type parameter, with the parameter its default names and the first argument that has it as its type.
struct Parameter {
    name: String,
    default: Option<usize>,
    argument: Option<usize>,
}

/// The members of a program's core: those of the values of each global, and those of the global.
#[derive(Default)]
struct Members {
    of_values: HashMap<(&'static str, String), Member>,
    of_global: HashMap<(&'static str, String), Member>,
    constants: HashMap<(&'static str, String), f64>,
}

/// Makes each call of a member of the core a call of its function when `is_sound`, the program having no errors, and
/// takes out the modules that nothing imports.
pub(crate) fn link(program: &mut Program, is_sound: bool) {
    let mut modules = std::mem::take(&mut program.modules);
    if is_sound {
        let members = Members::of(program, &modules);
        for module in &mut modules {
            let mut calls = Calls { program, members: &members, file: module.file, used: Vec::new() };
            change_expressions(&mut module.ast, &mut |expr| calls.change(expr));
            // What is still a member of a global is a value, not what a call calls.
            change_expressions(&mut module.ast, &mut |expr| calls.change_value(expr));
            let used = calls.used.into_iter().filter(|file| *file != module.file);
            let new: Vec<usize> = used.filter(|file| !module.imports.contains(file)).collect();
            module.imports.extend(new);
            module.imports.sort_unstable();
            module.imports.dedup();
        }
    }
    program.set_modules(modules);
}

impl Members {
    fn of(program: &Program, modules: &[crate::ir::ModuleIr]) -> Self {
        let mut out = Self::default();
        for module in modules {
            let global = MODULES.iter().find(|(name, ..)| *name == module.name).and_then(|(.., global)| *global);
            let Some(global) = global else { continue };
            let constants = constants(&module.ast);
            out.constants.extend(constants.into_iter().map(|(name, value)| ((global, name), value)));
            for (name, symbol) in &module.export_symbols {
                let symbol = program.target_of(*symbol);
                let info = &program.symbols[symbol];
                let Some(function) = declared(&module.ast, info.decl) else { continue };
                let member = Member {
                    symbol,
                    ty: info.ty,
                    file: module.file,
                    parameters: parameters(function),
                    forwards: forwarded(program, module.file, function),
                };
                let first = function.params.first().map(|param| &param.pat);
                let of_value = matches!(first, Some(Pat::Ident(first)) if &*first.id.sym == RECEIVER);
                let list = if of_value { &mut out.of_values } else { &mut out.of_global };
                list.insert((global, name.clone()), member);
            }
        }
        out
    }
}

/// The function whose name is at `span`.
fn declared(module: &Module, span: Span) -> Option<&Function> {
    module.body.iter().find_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::Fn(function) if function.ident.span == span => Some(&*function.function),
            _ => None,
        },
        ModuleItem::Stmt(Stmt::Decl(Decl::Fn(function))) if function.ident.span == span => Some(&*function.function),
        _ => None,
    })
}

fn parameters(function: &Function) -> Vec<Parameter> {
    let params = function.type_params.iter().flat_map(|list| &list.params);
    let names: Vec<String> = params.clone().map(|param| param.name.sym.to_string()).collect();
    let position = |ty: &TsType| match ty {
        TsType::TsTypeRef(reference) => match &reference.type_name {
            TsEntityName::Ident(name) => names.iter().position(|n| *n == *name.sym),
            TsEntityName::TsQualifiedName(_) => None,
        },
        _ => None,
    };
    let defaults = params.map(|param| param.default.as_deref().and_then(position));
    let types = function.params.iter().filter_map(|param| match &param.pat {
        Pat::Ident(name) if &*name.id.sym == RECEIVER => None,
        Pat::Ident(name) => Some(name.type_ann.as_deref().and_then(|ann| position(&ann.type_ann))),
        _ => Some(None),
    });
    let types: Vec<Option<usize>> = types.collect();
    let argument = |of: usize| types.iter().position(|ty| *ty == Some(of));
    let all = names.iter().cloned().zip(defaults).enumerate();
    all.map(|(i, (name, default))| Parameter { name, default, argument: argument(i) }).collect()
}

/// The native function that `function` of the module of `file` only calls, with its own parameters in their order.
fn forwarded(program: &Program, file: usize, function: &Function) -> Option<Native> {
    let [Stmt::Return(ReturnStmt { arg: Some(result), .. })] = &*function.body.as_ref()?.stmts else { return None };
    let Expr::Call(CallExpr { callee: Callee::Expr(callee), args, .. }) = &**result else { return None };
    let Expr::Ident(callee) = &**callee else { return None };
    let is_parameter = |(param, arg): (&rtc_swc::ast::Param, &ExprOrSpread)| {
        matches!((&param.pat, &*arg.expr), (Pat::Ident(param), Expr::Ident(arg))
            if param.id.sym == arg.sym && !param.id.optional && arg.sym != *RECEIVER)
    };
    if function.type_params.is_some()
        || args.len() != function.params.len()
        || !function.params.iter().zip(args).all(is_parameter)
    {
        return None;
    }
    let symbol = program.target_of(program.symbol_of(file, callee)?);
    let info = &program.symbols[symbol];
    let native = Native { symbol, ty: info.ty, file: info.file, parameters: args.len() };
    program.declares_natives(info.file).then_some(native)
}

/// The constants that `module` exports: each is a number, or an operation on numbers.
fn constants(module: &Module) -> Vec<(String, f64)> {
    let exports = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::Var(var) => var.decls.first(),
            _ => None,
        },
        _ => None,
    });
    let values = exports.filter_map(|var| match &var.name {
        Pat::Ident(name) => Some((name.id.sym.to_string(), value_of(var.init.as_deref()?)?)),
        _ => None,
    });
    values.collect()
}

fn value_of(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Lit(Lit::Num(number)) => Some(number.value),
        Expr::Unary(unary) if unary.op == UnaryOp::Minus => value_of(&unary.arg).map(|value| -value),
        Expr::Bin(binary) if binary.op == BinaryOp::Div => Some(value_of(&binary.left)? / value_of(&binary.right)?),
        _ => None,
    }
}

struct Calls<'p> {
    program: &'p mut Program,
    members: &'p Members,
    file: usize,
    /// The files of the functions called.
    used: Vec<usize>,
}

impl Calls<'_> {
    fn change(&mut self, expr: &mut Expr) {
        let given = self.program.type_of(self.file, expr);
        match expr {
            Expr::Call(call) => self.call(call, given),
            Expr::OptChain(chain) => self.chain(chain, given),
            _ => {}
        }
    }

    /// Changes a member of a global that is read: a constant, or a function that something else will call.
    fn change_value(&mut self, expr: &mut Expr) {
        let Expr::Member(member) = &*expr else { return };
        let (Some(global), MemberProp::Ident(name)) = (self.global(&member.obj), &member.prop) else { return };
        let Some(global) = known_global(global) else { return };
        let key = (global, name.sym.to_string());
        if let Some(value) = self.members.constants.get(&key) {
            let literal = Expr::Lit(Lit::Num(Number { span: member.span, value: *value, raw: None }));
            self.program.set_type(self.file, &literal, well_known::NUMBER);
            *expr = literal;
        } else if let Some(found) = self.members.of_global.get(&key).filter(|found| found.parameters.is_empty()) {
            let ident = Ident::from(name.clone());
            self.program.set_reference(self.file, &ident, (found.symbol, found.ty));
            self.used.push(found.file);
            *expr = Expr::Ident(ident);
        }
    }

    fn call(&mut self, call: &mut CallExpr, given: Option<TypeId>) {
        let Callee::Expr(callee) = &call.callee else { return };
        let Expr::Member(member) = unparenthesized(callee) else { return };
        let Some((name, receiver)) = self.member(member, &call.args, (call.span, given)) else { return };
        call.args.splice(0..0, receiver);
        call.callee = Callee::Expr(Box::new(Expr::Ident(name)));
    }

    /// `a?.m(b)` keeps its `?.` in a call of the function whose first argument is what may be missing.
    fn chain(&mut self, chain: &mut OptChainExpr, given: Option<TypeId>) {
        let OptChainBase::Call(call) = &mut *chain.base else { return };
        // `a.m?.(b)` on a member that is always there is `a.m(b)`.
        let (member, optional) = match unparenthesized(&call.callee) {
            Expr::Member(member) => (member, false),
            Expr::OptChain(OptChainExpr { base, optional, .. }) => match &**base {
                OptChainBase::Member(member) => (member, *optional),
                OptChainBase::Call(_) => return,
            },
            _ => return,
        };
        let Some((name, receiver)) = self.member(member, &call.args, (call.span, given)) else { return };
        call.args.splice(0..0, receiver);
        *call.callee = Expr::Ident(name);
        chain.optional = optional;
    }

    /// The name of the function that the call at `span` of `member` with `args`, which gives a `result`, calls, and its
    /// receiver when it takes one.
    fn member(
        &mut self,
        member: &MemberExpr,
        args: &[ExprOrSpread],
        (span, result): (Span, Option<TypeId>),
    ) -> Option<(Ident, Option<ExprOrSpread>)> {
        let MemberProp::Ident(name) = &member.prop else { return None };
        let members = self.members;
        let last = args.last().and_then(|arg| self.program.type_of(self.file, &arg.expr));
        let last = last.map(|ty| self.program.types.expand(ty));
        let takes_function = last
            .is_some_and(|ty| matches!(self.program.types.get(ty), Type::Object { calls, .. } if !calls.is_empty()));
        let (group, global, elements) = if let Some(global) = self.global(&member.obj) {
            (&members.of_global, global, None)
        } else {
            let object = self.program.type_of(self.file, &member.obj)?;
            let (global, elements) = receiver(&mut self.program.types, object)?;
            (&members.of_values, global, Some(elements))
        };
        let found = find(group, global, &name.sym, args, takes_function)?;
        let of_receiver = elements.is_some();
        let given = self.program.type_arguments_at(self.file, span).map(|given| given.arguments.clone());
        let given: Vec<TypeId> = elements.into_iter().flatten().chain(given.into_iter().flatten()).collect();
        let arguments = found.parameters.iter().enumerate().fold(Vec::new(), |mut all: Vec<TypeId>, (i, param)| {
            let default = param.default.and_then(|default| all.get(default).copied());
            let made = result.filter(|_| param.name == MADE).and_then(|ty| receiver(&mut self.program.types, ty));
            let made = made.and_then(|(_, elements)| elements.first().copied());
            let told = made.or(given.get(i).copied()).or(default);
            let of_argument = |calls: &mut Self| {
                let ty = calls.program.type_of(calls.file, &args.get(param.argument?)?.expr)?;
                Some(calls.program.types.widen(ty))
            };
            all.push(told.or_else(|| of_argument(self)).unwrap_or(well_known::UNKNOWN));
            all
        });
        let names = found.parameters.iter().map(|param| param.name.clone()).collect();
        let mut ident = Ident::from(name.clone());
        let is_plain = args.iter().all(|arg| arg.spread.is_none());
        let native = found.forwards.as_ref().filter(|native| is_plain && native.parameters == args.len());
        let (symbol, ty, file) = native.map_or((found.symbol, found.ty, found.file), |n| (n.symbol, n.ty, n.file));
        if native.is_some() {
            // The passes know a native function by its name.
            ident.sym = self.program.symbols[symbol].name.as_str().into();
        }
        self.program.set_call((self.file, span), &ident, (symbol, ty), (names, arguments));
        self.used.push(file);
        let object = of_receiver.then(|| ExprOrSpread { spread: None, expr: member.obj.clone() });
        Some((ident, object))
    }

    /// The name of the global of the library that `expr` is.
    fn global<'e>(&self, expr: &'e Expr) -> Option<&'e str> {
        let Expr::Ident(name) = unparenthesized(expr) else { return None };
        self.program.symbol_of(self.file, name).is_none().then_some(&*name.sym)
    }
}

/// `name`, when it is a global whose members a module has.
fn known_global(name: &str) -> Option<&'static str> {
    MODULES.iter().find_map(|(.., known)| known.filter(|known| *known == name))
}

/// The member `name` that a call with `args` calls: the one for that many arguments, or for a function as the last one,
/// if there is one.
fn find<'m>(
    members: &'m HashMap<(&'static str, String), Member>,
    global: &str,
    name: &str,
    args: &[ExprOrSpread],
    takes_function: bool,
) -> Option<&'m Member> {
    let global = known_global(global)?;
    let exact = args.iter().all(|arg| arg.spread.is_none()).then(|| format!("{name}${}", args.len()));
    let of_function = takes_function.then(|| format!("{name}$f"));
    let of_count = exact.into_iter().chain(of_function).find_map(|name| members.get(&(global, name)));
    of_count.or_else(|| members.get(&(global, name.to_owned())))
}

/// The global whose members a value of type `ty` has, with the type arguments of that value.
fn receiver(types: &mut Interner, ty: TypeId) -> Option<(&'static str, Vec<TypeId>)> {
    let ty = types.expand(ty);
    match types.get(ty).clone() {
        Type::Array { element, .. } => Some(("Array", vec![element])),
        Type::String | Type::StringLiteral(_) => Some(("String", Vec::new())),
        Type::Number | Type::NumberLiteral(_) => Some(("Number", Vec::new())),
        Type::EnumMember { value, .. } => receiver(types, value),
        Type::Param(param) => types.constraint(param).and_then(|constraint| receiver(types, constraint)),
        // The value before a `?.`.
        Type::Union(members) => {
            let mut present = members.into_iter().filter(|ty| !matches!(types.get(*ty), Type::Undefined | Type::Null));
            let first = present.next()?;
            let others: Vec<TypeId> = present.collect();
            let found = receiver(types, first)?;
            // Two arrays may have elements of different types.
            let is_same = |ty| found.1.is_empty() && receiver(types, ty).as_ref() == Some(&found);
            others.into_iter().all(is_same).then_some(found)
        }
        _ => None,
    }
}

fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => unparenthesized(&inner.expr),
        _ => expr,
    }
}
