//! The calls of `comptime`: each one calls a function without parameters, which evaluates the
//! closure. The build runs that function and puts its result in the place of its code.
//!
//! The build does not run the top level of the modules of the program. A function for each of their declarations gives
//! its bindings their value, and the build runs those that the closures need.

use rtc_analysis::model::Node;
use rtc_analysis::subst::Env;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::{CallExpr, Decl, Expr, Function, ModuleDecl, ModuleItem, Stmt, VarDecl};
use rtc_swc::common::{Span, Spanned};
use rtc_types::APPLICATION;
use rtc_types::intern::{TypeId, well_known};
use rtc_types::ir::{ModuleIr, SymbolId};
use rtc_types::walk::{Visit, walk_expr, walk_function, walk_item, walk_module};

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;
use crate::functions::{Source, emit};
use crate::modules::bindings;

/// What the name of a function that runs a declaration has after the name of its module.
pub const PREPARE: &str = "#@prepare";
/// The same for the declaration of a variable that the program assigns again. It starts as [`PREPARE`].
pub const CHANGING: &str = "#@prepare-changing";
/// The same for a function that evaluates a call.
const EVALUATE: &str = "#@comptime";
/// The start of the names of the modules of the library, whose top level the build runs whole.
const LIBRARY: &str = "rt:";

/// Whether `name`, that of a module or of something in one, is of the library. The router is code of the project: the
/// build of a page runs only the declarations that the page needs, and not those of every route.
#[must_use]
pub fn is_library(name: &str) -> bool {
    let is_router = |rest: &str| rest.is_empty() || rest.starts_with('#');
    name.starts_with(LIBRARY) && !name.strip_prefix(APPLICATION).is_some_and(is_router)
}

/// A call of `comptime` in the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    /// The call.
    pub node: Node,
    /// The constant that holds its result, which other calls can use.
    pub constant: Option<SymbolId>,
}

/// The function that evaluates a call of `comptime`. A call in generic code has one for each list of type arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluated {
    /// The call.
    pub node: Node,
    /// The name of the function.
    pub function: String,
    /// Whether the program gets a copy of the result that it may write, and not the constant.
    pub is_copied: bool,
    /// Whether the result is the text of a call of `protobuf.schema`, the one at `node`. The program gets the fields of the
    /// message in its place.
    pub is_schema: bool,
    /// The function that gives the promise for which the build waits before it calls this one, for the pages of a route.
    /// Their text is not of the program.
    pub start: Option<String>,
}

/// The function written at a place.
struct Written<'s> {
    span: Span,
    found: Option<Source<'s>>,
}

impl<'s> Visit<'s> for Written<'s> {
    fn function(&mut self, function: &'s Function) {
        if function.span == self.span {
            self.found = Source::function(function);
        }
        walk_function(self, function);
    }

    fn expr(&mut self, expr: &'s Expr) {
        if let Expr::Arrow(arrow) = expr
            && arrow.span == self.span
        {
            self.found = Some(Source::arrow(arrow));
        }
        walk_expr(self, expr);
    }
}

/// Whether the walk met an `await` outside every function.
struct Awaits(bool);

impl<'s> Visit<'s> for Awaits {
    fn function(&mut self, _: &'s Function) {}

    fn expr(&mut self, expr: &'s Expr) {
        match expr {
            Expr::Arrow(_) => {}
            Expr::Await(_) => self.0 = true,
            _ => walk_expr(self, expr),
        }
    }
}

/// The declarations of `item`, each as an item of its own; none for what declares no value.
fn declarations(item: &ModuleItem) -> Vec<ModuleItem> {
    let decl = match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => decl,
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(_) | ModuleDecl::ExportDefaultDecl(_)) => {
            return vec![item.clone()];
        }
        _ => return Vec::new(),
    };
    let stmt = |decl| ModuleItem::Stmt(Stmt::Decl(decl));
    match decl {
        Decl::Var(vars) => {
            let one = |declarator: &_| VarDecl { decls: vec![Clone::clone(declarator)], ..(**vars).clone() };
            vars.decls.iter().map(|declarator| stmt(Decl::Var(Box::new(one(declarator))))).collect()
        }
        Decl::Class(_) => vec![stmt(decl.clone())],
        _ => Vec::new(),
    }
}

impl ModuleCx<'_> {
    /// A function for each declaration of a value of the module, in their order. One that waits has none, so
    /// what needs it is refused. A binding that the program assigns again is told in the name: a page of the build may use
    /// it, and a closure of `comptime` may not.
    pub fn preparations(&mut self, module: &ModuleIr) {
        let runs = self.shared.options.runs || !self.shared.comptime.is_empty();
        if !runs || is_library(&module.name) {
            return;
        }
        for item in module.ast.body.iter().flat_map(declarations) {
            let mut awaits = Awaits(false);
            walk_item(&mut awaits, &item);
            let model = self.shared.model;
            let is_assigned =
                bindings(&item, module, self.shared.symbols).into_iter().any(|symbol| model.is_assigned(symbol));
            if awaits.0 {
                continue;
            }
            let kind = if is_assigned { CHANGING } else { PREPARE };
            let name = self.unique_name(format!("{}{kind}", self.out.name));
            let signature = Signature::new(Vec::new(), Type::Void);
            let done = emit(self, name, item.span(), &signature, None, |function, _| {
                function.item(&item, module)?;
                function.body.end(Op::Return(None));
                Ok(())
            });
            self.unsupported.extend(done.err());
        }
    }

    /// The function that evaluates the call at `node` with the type arguments in force, when it has one.
    fn evaluated_at(&self, node: Node) -> Option<String> {
        let found = self.evaluated.iter().find(|(evaluated, env)| evaluated.node == node && *env == self.env);
        found.map(|(evaluated, _)| evaluated.function.clone())
    }
}

impl FunctionCx<'_, '_> {
    /// The value of `call` when it is one of `comptime`.
    pub fn comptime(&mut self, expr: &Expr, call: &CallExpr) -> Lower<Option<Value>> {
        let node = Node::new(self.cx.file, call.span);
        let Some(argument) = call.args.first().filter(|_| self.cx.shared.comptime.iter().any(|c| c.node == node))
        else {
            return Ok(None);
        };
        let checked = self.checked(expr)?;
        let ty = if checked == well_known::NEVER { well_known::UNDEFINED } else { checked };
        let ret = self.cx.value_type(ty, call.span)?;
        let function = match self.cx.evaluated_at(node) {
            Some(known) => known,
            None => self.evaluation(node, &argument.expr, (checked, &ret), call.span)?,
        };
        let value = self.call_op(Op::Call { function, args: Vec::new() }, ret);
        if checked == well_known::NEVER {
            let value = self.never(Type::Undefined);
            self.body.kill();
            return Ok(Some(value));
        }
        Ok(Some(value))
    }

    /// Makes the function that gives what `argument`, a function, gives.
    fn evaluation(
        &mut self,
        node: Node,
        argument: &Expr,
        (checked, ret): (TypeId, &Type),
        span: Span,
    ) -> Lower<String> {
        let name = self.cx.unique_name(format!("{}{EVALUATE}", self.cx.out.name));
        let signature = Signature::new(Vec::new(), ret.clone());
        emit(self.cx, name.clone(), span, &signature, None, |function, _| {
            let closure = function.evaluated_closure(argument)?;
            let arguments = Arguments { args: &[], span, by_native: false, texts: None };
            let value = function.call_value(closure, argument, &arguments)?;
            function.return_value(value, span)
        })?;
        let is_copied = self.cx.program().is_copied_result(self.cx.file, span) || self.cx.has_written(checked);
        let env: Env = self.cx.env.clone();
        self.cx
            .evaluated
            .push((Evaluated { node, function: name.clone(), is_copied, is_schema: false, start: None }, env));
        Ok(name)
    }

    /// The text `source` of the call at `span` of `protobuf.schema`, when a call of `comptime` gives it: a function of its
    /// own evaluates it.
    pub fn schema_text(&mut self, source: &Expr, span: Span) -> Lower<Option<Value>> {
        let own = bare(source);
        let holds = |call: &Call| match own {
            Expr::Call(written) => call.node == Node::new(self.cx.file, written.span),
            _ => call.constant.is_some() && call.constant == self.cx.named(own),
        };
        if !self.cx.shared.comptime.iter().any(holds) {
            return Ok(None);
        }
        let node = Node::new(self.cx.file, span);
        let function = match self.cx.evaluated_at(node) {
            Some(known) => known,
            None => self.schema_evaluation(node, own, span)?,
        };
        // The code of the function does not go to its call, as that of `schema` may: the build puts its result there.
        Ok(Some(self.body.emit(Op::Call { function, args: Vec::new() }, Type::Str)))
    }

    /// Makes the function that gives the text `source`.
    fn schema_evaluation(&mut self, node: Node, source: &Expr, span: Span) -> Lower<String> {
        let name = self.cx.unique_name(format!("{}{EVALUATE}", self.cx.out.name));
        let signature = Signature::new(Vec::new(), Type::Str);
        emit(self.cx, name.clone(), span, &signature, None, |function, _| {
            if let Some(symbol) = function.cx.named(source).filter(|symbol| function.is_local(*symbol)) {
                function.define_result(symbol, span)?;
            }
            let value = function.expr(source)?;
            function.return_value(value, span)
        })?;
        let env: Env = self.cx.env.clone();
        let evaluated = Evaluated { node, function: name.clone(), is_copied: false, is_schema: true, start: None };
        self.cx.evaluated.push((evaluated, env));
        Ok(name)
    }

    /// The closure of `argument` in the function that evaluates it, where the variables it captures are the results of
    /// other calls.
    fn evaluated_closure(&mut self, argument: &Expr) -> Lower<Value> {
        let (own, span) = (bare(argument), argument.span());
        let local = self.cx.named(own).filter(|symbol| self.is_local(*symbol));
        let written = match own {
            Expr::Arrow(arrow) => Some(arrow.span),
            Expr::Fn(function) => Some(function.function.span),
            _ => local.and_then(|symbol| {
                let model = self.cx.shared.model;
                model.function_of(symbol).map(|function| model.functions[function].node.span())
            }),
        };
        let Some(written) = written else { return self.expr(argument) };
        for symbol in self.cx.captures.of(written).to_vec() {
            self.define_result(symbol, span)?;
        }
        if local.is_none() {
            return self.expr(argument);
        }
        let mut found = Written { span: written, found: None };
        if let Some(module) = self.cx.program().module(self.cx.file) {
            walk_module(&mut found, &module.ast);
        }
        let Some(source) = found.found else { return self.fail(span, "the function that `comptime` runs") };
        let ty = self.checked(argument)?;
        self.closure(&format!("{}.@function", self.name), &source, ty)
    }

    /// Gives `symbol`, a constant of the function around the call, the result it holds.
    fn define_result(&mut self, symbol: SymbolId, span: Span) -> Lower<()> {
        let holder = self.cx.shared.comptime.iter().find(|call| call.constant == Some(symbol));
        let Some(function) = holder.and_then(|call| self.cx.evaluated_at(call.node)) else {
            return self.fail(span, "a variable that `comptime` has no value for");
        };
        let ret = self.cx.out.functions.iter().find(|f| f.name == function).map(|f| f.ret.clone());
        let ret = ret.unwrap_or(Type::Undefined);
        self.open_symbol(symbol, span)?;
        let value = self.call_op(Op::Call { function, args: Vec::new() }, ret);
        self.define(symbol, value, span)
    }
}
