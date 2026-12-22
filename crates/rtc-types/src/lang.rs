//! The members of the language core that `std/lang/` has in TypeScript (019 FR-017). Their modules join a program that
//! may use one of them, and when it has no errors each call of a member becomes a call of the member's function, with
//! the receiver as its first argument: what reads the program after the checker finds nothing but declared functions.

use std::collections::HashMap;

use rtc_swc::ast::{
    CallExpr, Callee, Decl, Expr, ExprOrSpread, Function, Ident, MemberExpr, MemberProp, Module, ModuleDecl,
    ModuleItem, OptChainBase, OptChainExpr, Pat, Stmt, TsEntityName, TsType,
};
use rtc_swc::common::Span;
use rtc_syntax::walk_mut::change_expressions;

use crate::File;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::{Program, SymbolId};

/// The folder of the modules, which no file of a project can be in.
const FOLDER: &str = "rt:lang/";

/// The name and the text of each module, and the global whose members it has.
const MODULES: [(&str, &str, Option<&str>); 3] = [
    ("rt:lang/array.ts", include_str!("../../../std/lang/array.ts"), Some("Array")),
    ("rt:lang/string.ts", include_str!("../../../std/lang/string.ts"), Some("String")),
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
    let written = text.lines().filter_map(|line| line.strip_prefix("export function "));
    let names = written.filter_map(|line| line.split(['<', '(', '$']).next());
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
}

/// A type parameter, with the parameter its default names.
struct Parameter {
    name: String,
    default: Option<usize>,
}

/// The members of a program's core: those of the values of each global, and those of the global.
#[derive(Default)]
struct Members {
    of_values: HashMap<(&'static str, String), Member>,
    of_global: HashMap<(&'static str, String), Member>,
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
            for (name, symbol) in &module.export_symbols {
                let symbol = program.target_of(*symbol);
                let info = &program.symbols[symbol];
                let Some(function) = declared(&module.ast, info.decl) else { continue };
                let member = Member { symbol, ty: info.ty, file: module.file, parameters: parameters(function) };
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
    names.iter().cloned().zip(defaults).map(|(name, default)| Parameter { name, default }).collect()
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
            all.push(made.or(given.get(i).copied()).or(default).unwrap_or(well_known::UNKNOWN));
            all
        });
        let names = found.parameters.iter().map(|param| param.name.clone()).collect();
        let ident = Ident::from(name.clone());
        self.program.set_call((self.file, span), &ident, (found.symbol, found.ty), (names, arguments));
        self.used.push(found.file);
        let object = of_receiver.then(|| ExprOrSpread { spread: None, expr: member.obj.clone() });
        Some((ident, object))
    }

    /// The name of the global of the library that `expr` is.
    fn global<'e>(&self, expr: &'e Expr) -> Option<&'e str> {
        let Expr::Ident(name) = unparenthesized(expr) else { return None };
        self.program.symbol_of(self.file, name).is_none().then_some(&*name.sym)
    }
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
    let (global, ..) = MODULES.iter().find_map(|(.., known)| known.filter(|known| *known == global).map(|k| (k,)))?;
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
        Type::EnumMember { value, .. } => receiver(types, value),
        Type::Param(param) => types.constraint(param).and_then(|constraint| receiver(types, constraint)),
        // The value before a `?.`.
        Type::Union(members) => {
            let mut present = members.into_iter().filter(|ty| !matches!(types.get(*ty), Type::Undefined | Type::Null));
            let first = present.next()?;
            let others: Vec<TypeId> = present.collect();
            let is_text = |ty| matches!(types.get(ty), Type::String | Type::StringLiteral(_));
            let is_one = others.is_empty() || (is_text(first) && others.into_iter().all(is_text));
            is_one.then(|| receiver(types, first)).flatten()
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
