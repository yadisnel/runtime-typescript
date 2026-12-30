//! Functions that give a generic decorator, such as `@tagged("x")` with `tagged` giving `<T>(target: T) => T`. A generic
//! function is no value of a program, so the function that gives the decorator takes its type parameters: it also takes
//! what the decorator is called with, before its own arguments, and each `@tagged("x")` passes it, so the checker infers
//! the types there as it does at the call of the decorator.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, CallExpr, Callee, Class, Decl, DefaultDecl, Expr, Function, FunctionBody, MemberProp,
    ModuleDecl, ModuleItem, Pat, Stmt, TsFnOrConstructorType, TsFnParam, TsType, TsTypeAnn, TsTypeParamDecl,
    VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{self, Visit};

use super::member;
use super::text::Edits;
use crate::binder::offset;
use crate::flow::unparenthesized;
use crate::intern::Type;
use crate::ir::{Program, SymbolId};

/// The calls that give a generic decorator, by the file and the start of each.
#[derive(Default)]
pub(super) struct Factories {
    made: HashMap<(usize, u32), Made>,
}

/// What a call that gives a generic decorator passes besides its arguments.
#[derive(Clone, Copy)]
pub(super) struct Made {
    /// How many of the parameters of the decorator: what it decorates and its context.
    pub passed: usize,
    /// How many type parameters of the function have an argument of their own, which says each.
    pub said: usize,
}

/// A function that gives a decorator, as it is written.
struct Factory<'a> {
    whole: Span,
    generic: Option<&'a TsTypeParamDecl>,
    ret: Option<&'a TsTypeAnn>,
    body: Body<'a>,
}

#[derive(Clone, Copy)]
enum Body<'a> {
    Block(&'a FunctionBody),
    Value(&'a Expr),
}

/// The type parameters and the parameters of a function that a factory gives.
struct Given<'a> {
    generic: &'a TsTypeParamDecl,
    params: Vec<&'a Pat>,
}

/// A change of the text of a file.
type Change = ((u32, u32), String);

impl Factories {
    /// The factories of the decorators of `classes`, each with its file, written again in `edits`.
    pub fn new<'t>(
        program: &mut Program,
        classes: &[(usize, &Class)],
        texts: &[&'t str],
        edits: &mut BTreeMap<usize, Edits<'t>>,
    ) -> Self {
        let mut uses: BTreeMap<SymbolId, Vec<(usize, u32, usize)>> = BTreeMap::new();
        for (file, class) in classes {
            let of_members = class.body.iter().flat_map(member::decorators);
            for decorator in class.decorators.iter().chain(of_members) {
                let Expr::Call(call) = unparenthesized(&decorator.expr) else { continue };
                if !is_generic(program, *file, &decorator.expr) {
                    continue;
                }
                if let Some(symbol) = called(program, *file, call) {
                    let said = call.type_args.as_ref().map_or(0, |args| args.params.len());
                    uses.entry(symbol).or_default().push((*file, offset(call.span.lo), said));
                }
            }
        }
        let mut out = Self::default();
        for (symbol, uses) in uses {
            let (file, decl) = (program.symbols[symbol].file, program.symbols[symbol].decl);
            let said = uses.iter().map(|(.., said)| *said).max().unwrap_or_default();
            let Some(text) = texts.get(file).map(|text| text.strip_prefix('\u{feff}').unwrap_or(text)) else {
                continue;
            };
            let Some(module) = program.module(file) else { continue };
            let mut finder = Finder { decl, found: None };
            walk::walk_module(&mut finder, &module.ast);
            let Some((passed, changes)) = finder.found.and_then(|factory| factory.changes(text, said)) else {
                continue;
            };
            let edits = edits.entry(file).or_insert_with(|| Edits::new(text));
            for (at, text) in changes {
                edits.replace(at, &text, at.0);
            }
            out.made.extend(uses.into_iter().map(|(file, at, _)| ((file, at), Made { passed, said })));
        }
        out
    }

    /// What the call of `file` passes, when it gives a generic decorator.
    pub fn made(&self, file: usize, call: &CallExpr) -> Option<Made> {
        self.made.get(&(file, offset(call.span.lo))).copied()
    }
}

/// Whether the decorator `expr` is a generic function.
fn is_generic(program: &mut Program, file: usize, expr: &Expr) -> bool {
    let Some(ty) = program.type_of(file, expr) else { return false };
    let ty = program.types.expand(ty);
    matches!(program.types.get(ty), Type::Object { calls, .. } if calls.iter().any(|call| !call.type_params.is_empty()))
}

/// The function that `call` names, where it is declared.
fn called(program: &Program, file: usize, call: &CallExpr) -> Option<SymbolId> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let mut symbol = named(program, file, unparenthesized(callee))?;
    // The bound stops a chain of imports of a program with errors.
    for _ in 0..program.symbols.len() {
        let Some(target) = program.symbols[symbol].target else { break };
        symbol = target;
    }
    let (file, decl) = (program.symbols[symbol].file, program.symbols[symbol].decl);
    program.symbols.iter().position(|one| one.file == file && one.decl == decl)
}

fn named(program: &Program, file: usize, callee: &Expr) -> Option<SymbolId> {
    match callee {
        Expr::Ident(name) => program.symbol_of(file, name),
        Expr::Member(member) => {
            let of = named(program, file, unparenthesized(&member.obj))?;
            let module = program.symbols[of].namespace?;
            let MemberProp::Ident(name) = &member.prop else { return None };
            let exports = &program.module(module)?.export_symbols;
            exports.iter().find(|(one, _)| *one == *name.sym).map(|(_, symbol)| *symbol)
        }
        _ => None,
    }
}

/// Looks for the function whose name is at `decl`.
struct Finder<'a> {
    decl: Span,
    found: Option<Factory<'a>>,
}

impl<'a> Finder<'a> {
    fn variable(&mut self, declarator: &'a VarDeclarator) {
        let Pat::Ident(name) = &declarator.name else { return };
        // The type a variable is written with is the one of its value.
        if name.id.span != self.decl || name.type_ann.is_some() {
            return;
        }
        self.found = declarator.init.as_deref().and_then(|value| match unparenthesized(value) {
            Expr::Arrow(arrow) => Some(Factory::of_arrow(arrow)),
            Expr::Fn(function) => Factory::of_function(&function.function),
            _ => None,
        });
    }
}

impl<'a> Visit<'a> for Finder<'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item
            && let DefaultDecl::Fn(function) = &export.decl
            && function.ident.as_ref().is_some_and(|name| name.span == self.decl)
        {
            self.found = Factory::of_function(&function.function);
        }
        walk::walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Fn(function) if function.ident.span == self.decl => {
                self.found = Factory::of_function(&function.function);
            }
            Decl::Var(var) => var.decls.iter().for_each(|one| self.variable(one)),
            _ => {}
        }
        walk::walk_decl(self, decl);
    }
}

impl<'a> Factory<'a> {
    fn of_function(function: &'a Function) -> Option<Self> {
        if function.is_async || function.is_generator || function.this_param.is_some() {
            return None;
        }
        Some(Self {
            whole: function.span,
            generic: function.type_params.as_deref(),
            ret: function.return_type.as_deref(),
            body: Body::Block(function.body.as_ref()?),
        })
    }

    fn of_arrow(arrow: &'a ArrowExpr) -> Self {
        Self {
            whole: arrow.span,
            generic: arrow.type_params.as_deref(),
            ret: arrow.return_type.as_deref(),
            body: match &*arrow.body {
                ArrowFunctionBody::FunctionBody(block) => Body::Block(block),
                ArrowFunctionBody::Expr(value) => Body::Value(value),
            },
        }
    }

    /// How many parameters of the decorator the function takes too, and the changes of `text` that make it take them
    /// after `said` parameters that say its own type parameters. None when it gives its decorators in another way.
    fn changes(&self, text: &str, said: usize) -> Option<(usize, Vec<Change>)> {
        let of = |span: Span| &text[offset(span.lo) as usize..offset(span.hi) as usize];
        let list = |generic: &TsTypeParamDecl| {
            let text = of(generic.span);
            let inside = text.strip_prefix('<').and_then(|text| text.strip_suffix('>')).unwrap_or(text);
            inside.trim().trim_end_matches(',').to_owned()
        };
        let given = self.given();
        let shown = self.ret.and_then(|ret| shown_generic(&ret.type_ann));
        let of_ret = shown.as_ref().map(|(generic, _)| list(generic));
        let mut changes = Vec::new();
        let away = |span: Span| ((offset(span.lo), offset(span.hi)), String::new());
        let (names, types) = if let Some((first, others)) = given.split_first() {
            let names = list(first.generic);
            if others.iter().any(|other| list(other.generic) != names) {
                return None;
            }
            changes.extend(given.iter().map(|one| away(one.generic.span)));
            match (&shown, self.ret) {
                (Some((generic, _)), _) if of_ret.as_ref() == Some(&names) => changes.push(away(generic.span)),
                // The names of the type it is written with are others: its functions say what it gives.
                (_, Some(ret)) => changes.push(away(ret.span)),
                _ => {}
            }
            (names, first.params.iter().map_while(|pat| annotation(pat)).map(of).collect::<Vec<_>>())
        } else {
            let (generic, params) = shown?;
            changes.push(away(generic.span));
            (of_ret?, params.into_iter().map_while(annotation_of_item).map(of).collect())
        };
        let passed = types.len().min(2);
        let mut params = String::new();
        for (index, own) in self.generic.iter().flat_map(|generic| &generic.params).take(said).enumerate() {
            let _ = write!(params, "$t{index}: {} | undefined, ", own.name.sym);
        }
        for (name, ty) in ["$first", "$context"].iter().zip(&types) {
            let _ = write!(params, "{name}: {ty}, ");
        }
        self.taken(text, &names, params, &mut changes);
        Some((passed, changes))
    }

    /// Adds the type parameters `names` and the parameters `params` before those of the function.
    fn taken(&self, text: &str, names: &str, params: String, changes: &mut Vec<Change>) {
        let from = match self.generic {
            Some(generic) => {
                let at = offset(generic.span.lo) + 1;
                changes.push(((at, at), format!("{names}, ")));
                offset(generic.span.hi)
            }
            None => offset(self.whole.lo),
        };
        let open = from + super::class::find(&text[from as usize..], "(");
        if self.generic.is_none() {
            changes.push(((open, open), format!("<{names}>")));
        }
        changes.push(((open + 1, open + 1), params));
    }

    /// The generic functions that the function gives, when it gives nothing else.
    fn given(&self) -> Vec<Given<'a>> {
        let (values, stmts) = match self.body {
            Body::Value(value) => (vec![value], &[][..]),
            Body::Block(block) => {
                let mut returns = Returns(Vec::new());
                block.stmts.iter().for_each(|stmt| returns.stmt(stmt));
                (returns.0, block.stmts.as_slice())
            }
        };
        let given: Option<Vec<Given<'a>>> = values.into_iter().map(|value| generic_function(value, stmts)).collect();
        let mut given = given.unwrap_or_default();
        given.sort_by_key(|one| one.generic.span.lo);
        given.dedup_by_key(|one| one.generic.span.lo);
        given
    }
}

/// The values of the `return`s of a function, without those of the functions in it.
struct Returns<'a>(Vec<&'a Expr>);

impl<'a> Visit<'a> for Returns<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(ret) = stmt {
            self.0.extend(ret.arg.as_deref());
        }
        walk::walk_stmt(self, stmt);
    }
    fn decl(&mut self, _: &'a Decl) {}
    fn expr(&mut self, _: &'a Expr) {}
}

/// The generic function that `value` is, or that it names among `stmts`.
fn generic_function<'a>(value: &'a Expr, stmts: &'a [Stmt]) -> Option<Given<'a>> {
    let of_function = |function: &'a Function| {
        let params = function.params.iter().map(|param| &param.pat).collect();
        Some(Given { generic: function.type_params.as_deref()?, params })
    };
    match unparenthesized(value) {
        Expr::Fn(function) => of_function(&function.function),
        Expr::Arrow(arrow) => {
            Some(Given { generic: arrow.type_params.as_deref()?, params: arrow.params.iter().collect() })
        }
        Expr::Ident(name) => stmts.iter().find_map(|stmt| match stmt {
            Stmt::Decl(Decl::Fn(function)) if function.ident.sym == name.sym => of_function(&function.function),
            Stmt::Decl(Decl::Var(var)) => {
                let is_it = |one: &&VarDeclarator| matches!(&one.name, Pat::Ident(own) if own.id.sym == name.sym);
                let value = var.decls.iter().find(is_it)?.init.as_deref()?;
                // The name of a variable for another is not followed.
                if matches!(unparenthesized(value), Expr::Ident(_)) { None } else { generic_function(value, &[]) }
            }
            _ => None,
        }),
        _ => None,
    }
}

/// The type parameters and the parameters of the generic function type `ty`.
fn shown_generic(ty: &TsType) -> Option<(&TsTypeParamDecl, Vec<&TsFnParam>)> {
    match ty {
        TsType::TsParenthesizedType(inner) => shown_generic(&inner.type_ann),
        TsType::TsFnOrConstructorType(TsFnOrConstructorType::TsFnType(function)) => {
            Some((function.type_params.as_deref()?, function.params.iter().filter(|param| !is_this(param)).collect()))
        }
        _ => None,
    }
}

fn is_this(param: &TsFnParam) -> bool {
    matches!(param, TsFnParam::Ident(name) if name.id.sym == "this")
}

fn annotation_of_item(param: &TsFnParam) -> Option<Span> {
    let written = match param {
        TsFnParam::Ident(name) => name.type_ann.as_ref(),
        TsFnParam::Array(array) => array.type_ann.as_ref(),
        TsFnParam::Object(object) => object.type_ann.as_ref(),
        TsFnParam::Rest(_) => None,
    };
    written.map(|written| written.type_ann.span())
}

fn annotation(pat: &Pat) -> Option<Span> {
    let written = match pat {
        Pat::Ident(name) => name.type_ann.as_ref(),
        Pat::Array(array) => array.type_ann.as_ref(),
        Pat::Object(object) => object.type_ann.as_ref(),
        Pat::Assign(assign) => return annotation(&assign.left),
        _ => None,
    };
    written.map(|written| written.type_ann.span())
}
