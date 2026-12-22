//! What the lowering of a module and of one of its functions keep while they work.

use std::collections::{HashMap, HashSet};

use rtc_analysis::model::{ClassId, Model};
use rtc_ir::{Function, Module, Op, Type, Value};
use rtc_swc::ast::{Expr, Ident};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::source_map::LineIndex;
use rtc_types::intern::TypeId;
use rtc_types::ir::{Program, SymbolId, SymbolKind};

use crate::assign::written_name;
use crate::body::Body;
use crate::captures::Captures;
use crate::objects::Objects;
use crate::places::Place;
use crate::{Options, Unsupported, runtime};

/// The result of lowering a construct.
pub(crate) type Lower<T> = Result<T, Unsupported>;

/// What the whole program shares.
pub(crate) struct Shared<'a> {
    pub program: &'a Program,
    pub options: Options,
    /// Its functions and its classes.
    pub model: &'a Model<'a>,
    /// The classes declared at the top level of a module, by their symbol.
    pub classes: HashMap<SymbolId, ClassId>,
    /// The shapes of the objects.
    pub objects: Objects,
    /// The symbol declared by the name at each span.
    pub symbols: &'a HashMap<(usize, Span), SymbolId>,
    /// The functions declared at the top level of a module.
    pub functions: HashSet<SymbolId>,
    /// The module bindings that something may read before their declaration runs.
    pub late: HashSet<SymbolId>,
}

/// The state of a module.
pub(crate) struct ModuleCx<'a> {
    pub shared: &'a Shared<'a>,
    pub file: usize,
    pub index: LineIndex<'a>,
    pub captures: Captures,
    pub out: Module,
    pub unsupported: Vec<Unsupported>,
    /// How many functions have each name, to tell apart those with the same one.
    pub names: HashMap<String, usize>,
    /// The shape of the instances of each class the module uses.
    pub class_shapes: HashMap<ClassId, u32>,
    /// The functions that call one of a signature through another, by both.
    pub adapters: HashMap<String, String>,
}

/// What `this` is in a function: a value, or a field of the environment of an arrow.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Receiver {
    Value(Value),
    Captured(u32),
}

/// The class a function is a member of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scope {
    pub class: ClassId,
    pub is_static: bool,
}

/// A statement a `break` or a `continue` can name.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub labels: Vec<String>,
    pub break_to: rtc_ir::BlockId,
    /// Where `continue` goes; none for a `switch` or a labelled block.
    pub continue_to: Option<rtc_ir::BlockId>,
    /// Whether a `break` without a label ends it.
    pub plain: bool,
}

/// The state of a function.
pub(crate) struct FunctionCx<'m, 'a> {
    pub cx: &'m mut ModuleCx<'a>,
    pub body: Body,
    pub name: String,
    /// Where each symbol of the function lives.
    pub places: HashMap<SymbolId, Place>,
    /// The type of its result.
    pub ret: Type,
    pub targets: Vec<Target>,
    /// The labels of the statement being lowered.
    pub labels: Vec<String>,
    /// The environment of a closure.
    pub env: Option<Value>,
    /// The instance the function runs on.
    pub this: Option<Receiver>,
    pub scope: Option<Scope>,
}

/// The symbol that `symbol` stands for, with its imports followed.
fn resolved(program: &Program, mut symbol: SymbolId) -> SymbolId {
    while let Some(target) = program.symbols[symbol].target {
        symbol = target;
    }
    symbol
}

/// The symbol a name of `file` refers to, the exported one for an import.
fn referred(program: &Program, file: usize, ident: &Ident) -> Option<SymbolId> {
    program.symbol_of(file, ident).map(|symbol| resolved(program, symbol))
}

/// The symbol `expr`, an expression of `file`, names: see [`ModuleCx::named`].
pub(crate) fn named(program: &Program, file: usize, expr: &Expr) -> Option<SymbolId> {
    match expr {
        Expr::Ident(ident) => referred(program, file, ident),
        Expr::Member(member) => {
            let Expr::Ident(module) = &*member.obj else { return None };
            let module = program.symbols[referred(program, file, module)?].namespace?;
            let name = written_name(&member.prop)?;
            let exports = &program.module(module)?.export_symbols;
            exports.iter().find(|(n, _)| *n == name).map(|(_, symbol)| resolved(program, *symbol))
        }
        _ => None,
    }
}

impl<'a> ModuleCx<'a> {
    pub fn program(&self) -> &'a Program {
        self.shared.program
    }

    /// The place of `span` in the source; the positions of the parser start at 1.
    pub fn span(&self, span: Span) -> rtc_ir::Span {
        let position = self.index.position(span.lo.0.saturating_sub(1));
        rtc_ir::Span { file: 0, line: position.line, column: position.column }
    }

    pub fn fail<T>(&self, span: Span, what: impl Into<String>) -> Lower<T> {
        Err(Unsupported { file: self.file, span, what: what.into() })
    }

    /// The symbol a declaration introduces.
    pub fn declared(&self, ident: &Ident) -> Lower<SymbolId> {
        let symbol = self.shared.symbols.get(&(self.file, ident.span)).copied();
        symbol.map_or_else(|| self.fail(ident.span, format!("the declaration of `{}`", ident.sym)), Ok)
    }

    /// The symbol a name refers to, the exported one for an import.
    pub fn referred(&self, ident: &Ident) -> Option<SymbolId> {
        referred(self.program(), self.file, ident)
    }

    /// The symbol `expr` names: a name, or a member of a module imported with `import * as`.
    pub fn named(&self, expr: &Expr) -> Option<SymbolId> {
        named(self.program(), self.file, expr)
    }

    /// Whether the symbol is a function declared at the top level of a module.
    pub fn is_function(&self, symbol: SymbolId) -> bool {
        self.shared.functions.contains(&symbol)
    }

    /// The name of a symbol of a module in the program.
    pub fn global_name(&self, symbol: SymbolId) -> String {
        let info = &self.program().symbols[symbol];
        let module = self.program().module(info.file).map_or("", |m| m.name.as_str());
        format!("{module}#{}", info.name)
    }

    /// The number of the global of `name` in this module, which declares it the first time.
    pub fn global(&mut self, name: String, ty: Type, external: bool) -> u32 {
        let found = self.out.globals.iter().position(|g| g.name == name);
        let index = found.unwrap_or_else(|| {
            self.out.globals.push(rtc_ir::Global { name, ty, external });
            self.out.globals.len() - 1
        });
        crate::ssa::index(index)
    }

    /// A name for a function that no other function of the module has.
    pub fn unique_name(&mut self, name: String) -> String {
        let count = self.names.entry(name.clone()).or_default();
        *count += 1;
        if *count == 1 { name } else { format!("{name}@{count}") }
    }

    /// Declares the function `name` of another module.
    pub fn declare(&mut self, name: &str, signature: rtc_ir::Signature) {
        if !self.out.declarations.iter().any(|d| d.name == name) {
            self.out.declarations.push(rtc_ir::Declaration { name: name.to_owned(), signature });
        }
    }
}

impl<'m, 'a> FunctionCx<'m, 'a> {
    pub fn new(cx: &'m mut ModuleCx<'a>, name: String, ret: Type, span: Span) -> Self {
        let body = Body::new(cx.span(span));
        Self {
            cx,
            body,
            name,
            places: HashMap::new(),
            ret,
            targets: Vec::new(),
            labels: Vec::new(),
            env: None,
            this: None,
            scope: None,
        }
    }

    pub fn fail<T>(&self, span: Span, what: impl Into<String>) -> Lower<T> {
        self.cx.fail(span, what)
    }

    /// Runs `lower` with the place of `span` for its instructions, and goes back to the one before.
    pub fn at<T>(&mut self, span: Span, lower: impl FnOnce(&mut Self) -> Lower<T>) -> Lower<T> {
        let before = std::mem::replace(&mut self.body.span, self.cx.span(span));
        let out = lower(self);
        self.body.span = before;
        out
    }

    /// The checker's type of `expr`.
    pub fn checked(&self, expr: &Expr) -> Lower<TypeId> {
        let ty = self.cx.program().type_of(self.cx.file, expr);
        ty.map_or_else(|| self.fail(expr.span(), "an expression without a type"), Ok)
    }

    /// The IR type of `expr`.
    pub fn type_at(&mut self, expr: &Expr) -> Lower<Type> {
        let ty = self.checked(expr)?;
        self.cx.value_type(ty, expr.span())
    }

    /// The type of `value`.
    pub fn ty(&self, value: Value) -> Type {
        self.body.type_of(value).clone()
    }

    /// Calls a runtime function; the `undefined` value for one that returns nothing.
    pub fn call_runtime(&mut self, name: &str, args: Vec<Value>) -> Value {
        let ret = runtime::declare(&mut self.cx.out, name);
        self.call_op(Op::CallRuntime { function: name.to_owned(), args }, ret)
    }

    /// Adds a call that gives a `ret`.
    pub fn call_op(&mut self, op: Op, ret: Type) -> Value {
        if ret == Type::Void {
            self.body.effect(op);
            return self.undefined();
        }
        self.body.emit(op, ret)
    }

    pub fn undefined(&mut self) -> Value {
        self.body.emit(Op::Undefined, Type::Undefined)
    }

    pub fn boolean(&mut self, value: bool) -> Value {
        self.int(Type::I1, i64::from(value))
    }

    pub fn int(&mut self, ty: Type, value: i64) -> Value {
        self.body.emit(Op::Iconst { ty: ty.clone(), value }, ty)
    }

    pub fn number(&mut self, value: f64) -> Value {
        self.body.emit(Op::Fconst { ty: Type::F64, bits: value.to_bits() }, Type::F64)
    }

    pub fn string(&mut self, value: &str) -> Value {
        self.body.emit(Op::Strconst(value.into()), Type::Str)
    }

    /// The function in SSA form.
    pub fn finish(self, span: Span) -> Lower<Function> {
        let at = self.cx.span(span);
        let (name, ret) = (self.name, self.ret);
        let (params, blocks) = match self.body.finish() {
            Ok(done) => done,
            Err(var) => return self.cx.fail(span, format!("variable {} read before it has a value", var.0)),
        };
        Ok(Function { name, params, ret, is_async: false, span: at, blocks })
    }

    /// Whether the symbol is a binding of a function, and not of a module.
    pub fn is_local(&self, symbol: SymbolId) -> bool {
        matches!(self.cx.program().symbols[symbol].kind, SymbolKind::Local | SymbolKind::Parameter)
    }
}
