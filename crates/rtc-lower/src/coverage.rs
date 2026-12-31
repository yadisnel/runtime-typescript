//! What the coverage of a program counts: its statements, its functions and the ways of its branches. Each
//! place has a number, which the code tells the runtime when it goes through it.

use std::collections::HashMap;

use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, BinExpr, BinaryOp, Class, ClassMember, Constructor, Decl, Expr, Function, IfStmt,
    MethodKind, Module, ModuleDecl, ModuleItem, Pat, PropName, Stmt, SwitchStmt, TsType,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{self, Visit};
use rtc_types::decorated::Rewritten;
use rtc_types::ir::Program;

use crate::context::FunctionCx;
use crate::exprs::bare;

/// What the name of a module of the library starts with: the coverage of a program does not count it.
const LIBRARY: &str = "rt:";
/// What a function without a name is called.
const NAMELESS: &str = "(anonymous)";

/// The modules whose code tells the runtime the places that it goes through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Counted {
    /// None.
    #[default]
    Nothing,
    /// Those of the project, for `rt test --coverage`.
    Program,
    /// Those of the standard library, for its own tests.
    Library,
}

/// What a place is, when two of them have the same text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// A statement, or an expression that a branch goes to.
    Code,
    /// The start of a function.
    Function,
    /// What an `if` without `else` and a `switch` without `default` do when nothing of them holds.
    Otherwise,
}

/// A place that the program goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its number, that no other place of the program has.
    pub number: u32,
    /// The byte of its file where it starts, from 0.
    pub at: u32,
}

/// A function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountedFunction {
    /// Its name; that of a method has its class before.
    pub name: String,
    /// Its start.
    pub place: Place,
}

/// A place that the program goes on from in more than one way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// The byte of its file where it starts, from 0.
    pub at: u32,
    /// Its ways, in the order of the text.
    pub ways: Vec<Place>,
}

/// What a module has to run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CountedModule {
    /// Its name in the program.
    pub name: String,
    /// The number of its first place; those of the others follow it, without a gap.
    pub start: u32,
    /// Its statements.
    pub statements: Vec<Place>,
    /// Its functions.
    pub functions: Vec<CountedFunction>,
    /// Its branches.
    pub branches: Vec<Branch>,
}

/// The number of each place of a module, by what it is and by its text.
type Numbers = HashMap<(Kind, Span), u32>;

/// The places of a program.
#[derive(Clone, Debug, Default)]
pub struct Coverage {
    /// The modules that are counted.
    pub modules: Vec<CountedModule>,
    /// The numbers of each file that is counted.
    numbers: HashMap<usize, Numbers>,
}

impl CountedModule {
    /// The places of the module `ast`, whose numbers begin at `start`.
    #[must_use]
    pub fn of(name: &str, ast: &Module, start: u32) -> Self {
        Self::numbered((name, None), ast, start).0
    }

    /// The same for a module with the text `rewritten` when it has decorators.
    fn numbered((name, rewritten): (&str, Option<&Rewritten>), ast: &Module, start: u32) -> (Self, Numbers) {
        let module = Self { name: name.to_owned(), start, ..Self::default() };
        let mut finder = Finder { numbers: Numbers::new(), module, class: None, name: None, rewritten };
        walk::walk_module(&mut finder, ast);
        (finder.module, finder.numbers)
    }
}

impl Coverage {
    /// The places of `program` without those of the library. They have the same numbers each time.
    #[must_use]
    pub fn of(program: &Program) -> Self {
        Self::among(program, |name| !name.starts_with(LIBRARY))
    }

    /// The places that the library has in `program`.
    #[must_use]
    pub fn of_library(program: &Program) -> Self {
        Self::among(program, |name| name.starts_with(LIBRARY))
    }

    /// The places of the modules that a build counts.
    pub(crate) fn for_build(program: &Program, counted: Counted) -> Option<Self> {
        match counted {
            Counted::Nothing => None,
            Counted::Program => Some(Self::of(program)),
            Counted::Library => Some(Self::of_library(program)),
        }
    }

    fn among(program: &Program, is_counted: impl Fn(&str) -> bool) -> Self {
        let mut all = Self::default();
        let mut start = 0;
        for module in program.modules.iter().filter(|m| is_counted(&m.name) && !m.name.ends_with(".d.ts")) {
            let written = (&*module.name, program.rewritten.get(&module.file));
            let (counted, numbers) = CountedModule::numbered(written, &module.ast, start);
            start += u32::try_from(numbers.len()).unwrap_or(0);
            all.modules.push(counted);
            all.numbers.insert(module.file, numbers);
        }
        all
    }

    fn number(&self, file: usize, kind: Kind, span: Span) -> Option<u32> {
        self.numbers.get(&file)?.get(&(kind, span)).copied()
    }
}

impl FunctionCx<'_, '_> {
    /// Tells the runtime that the code goes through a place, when the build counts it.
    pub fn covered(&mut self, kind: Kind, span: Span) {
        let Some(coverage) = &self.cx.shared.coverage else { return };
        let Some(number) = coverage.number(self.cx.file, kind, span) else { return };
        let number = self.int(rtc_ir::Type::I32, number.into());
        self.call_runtime("rt_test_cover", vec![number]);
    }
}

struct Finder<'t> {
    /// The text that was compiled, when it is not the one that was written.
    rewritten: Option<&'t Rewritten>,
    numbers: Numbers,
    module: CountedModule,
    /// The class whose members are being read.
    class: Option<String>,
    /// The name that the next function takes.
    name: Option<String>,
}

impl Finder<'_> {
    /// Whether the part of the text at `span` is of the person who wrote it, and not of what a decorator needs.
    fn is_written(&self, span: Span) -> bool {
        self.rewritten.is_none_or(|text| text.is_written(span.hi.0.saturating_sub(2)))
    }

    /// Where a part of the text starts in what was written. The parser counts from 1.
    fn start_of(&self, span: Span) -> u32 {
        let at = span.lo.0 - 1;
        self.rewritten.map_or(at, |text| text.before(at))
    }

    /// The place of a part of the text, the same one each time.
    fn place(&mut self, kind: Kind, span: Span) -> Place {
        let next = self.module.start + u32::try_from(self.numbers.len()).unwrap_or(0);
        let number = *self.numbers.entry((kind, span)).or_insert(next);
        Place { number, at: self.start_of(span) }
    }

    fn statement(&mut self, span: Span) {
        if !self.is_written(span) {
            return;
        }
        let place = self.place(Kind::Code, span);
        self.module.statements.push(place);
    }

    fn function_at(&mut self, span: Span, name: Option<String>) {
        if !self.is_written(span) {
            return;
        }
        let place = self.place(Kind::Function, span);
        let name = name.unwrap_or_else(|| NAMELESS.to_owned());
        self.module.functions.push(CountedFunction { name, place });
    }

    fn branch(&mut self, span: Span, ways: &[(Kind, Span)]) {
        if !self.is_written(span) {
            return;
        }
        let ways = ways.iter().map(|(kind, span)| self.place(*kind, *span)).collect();
        self.module.branches.push(Branch { at: self.start_of(span), ways });
    }

    fn if_else(&mut self, stmt: &IfStmt) {
        let otherwise = stmt.alt.as_ref().map_or((Kind::Otherwise, stmt.span), |alt| (Kind::Code, alt.span()));
        self.branch(stmt.span, &[(Kind::Code, stmt.cons.span()), otherwise]);
    }

    fn switch(&mut self, stmt: &SwitchStmt) {
        let cases = stmt.cases.iter().map(|case| (Kind::Code, case.span));
        let has_default = stmt.cases.iter().any(|case| case.test.is_none());
        let otherwise = (!has_default).then_some((Kind::Otherwise, stmt.span));
        self.branch(stmt.span, &cases.chain(otherwise).collect::<Vec<_>>());
    }

    /// A chain of `&&`, `||` and `??`: each operand is a way.
    fn logical<'a>(&mut self, chain: &'a BinExpr) {
        let mut operands: Vec<&'a Expr> = Vec::new();
        operands_of(chain, &mut operands);
        let ways: Vec<_> = operands.iter().map(|operand| (Kind::Code, operand.span())).collect();
        self.branch(chain.span, &ways);
        for operand in operands {
            self.expr(operand);
        }
    }

    /// The name of a member, after that of its class.
    fn member_name(&self, key: &str) -> String {
        self.class.as_ref().map_or_else(|| key.to_owned(), |class| format!("{class}.{key}"))
    }

    /// Reads what `walk` reads with a name for its function, or for the members of its class.
    fn named(&mut self, name: Option<String>, walk: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.name, name);
        walk(self);
        self.name = before;
    }
}

fn is_logical(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing)
}

fn operands_of<'a>(chain: &'a BinExpr, out: &mut Vec<&'a Expr>) {
    for side in [&chain.left, &chain.right] {
        match bare(side) {
            Expr::Bin(inner) if is_logical(inner.op) => operands_of(inner, out),
            operand => out.push(operand),
        }
    }
}

fn key_name(key: &PropName) -> Option<String> {
    match key {
        PropName::Ident(name) => Some(name.sym.to_string()),
        PropName::Str(text) => Some(text.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) = item {
            self.statement(bare(&export.expr).span());
        }
        walk::walk_item(self, item);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        if !matches!(stmt, Stmt::Block(_) | Stmt::Empty(_) | Stmt::Labeled(_) | Stmt::Decl(_)) {
            self.statement(stmt.span());
        }
        match stmt {
            Stmt::If(stmt) => self.if_else(stmt),
            Stmt::Switch(stmt) => self.switch(stmt),
            _ => {}
        }
        walk::walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Var(vars) if !vars.declare => {
                self.statement(vars.span);
                for one in &vars.decls {
                    let name = if let Pat::Ident(name) = &one.name { Some(name.id.sym.to_string()) } else { None };
                    self.pat(&one.name);
                    self.named(name, |finder| one.init.iter().for_each(|value| finder.expr(value)));
                }
            }
            Decl::Fn(function) => {
                self.named(Some(function.ident.sym.to_string()), |finder| finder.function(&function.function));
            }
            Decl::Class(class) => {
                self.named(Some(class.ident.sym.to_string()), |finder| finder.class(&class.class));
            }
            Decl::Var(_) | Decl::TsInterface(_) | Decl::TsTypeAlias(_) | Decl::TsEnum(_) => {}
            _ => walk::walk_decl(self, decl),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        // Only the value itself has the name of its variable.
        let name = self.name.take().filter(|_| matches!(expr, Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_)));
        match expr {
            Expr::Cond(cond) => {
                let ways = [&cond.cons, &cond.alt].map(|way| (Kind::Code, bare(way).span()));
                self.branch(cond.span, &ways);
                walk::walk_expr(self, expr);
            }
            Expr::Bin(chain) if is_logical(chain.op) => self.logical(chain),
            Expr::Arrow(arrow) => {
                self.function_at(arrow.span, name);
                self.arrow_body(arrow);
                walk::walk_expr(self, expr);
            }
            _ => self.named(name, |finder| walk::walk_expr(finder, expr)),
        }
    }

    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Assign(assign) = pat {
            self.branch(assign.span, &[(Kind::Code, bare(&assign.right).span())]);
        }
        walk::walk_pat(self, pat);
    }

    fn function(&mut self, function: &'a Function) {
        let name = self.name.take();
        // An overload and a method without code run nothing.
        if function.body.is_some() {
            self.function_at(function.span, name);
            walk::walk_function(self, function);
        }
    }

    fn class(&mut self, class: &'a Class) {
        let name = self.name.take();
        let outer = std::mem::replace(&mut self.class, name);
        class.super_class.iter().for_each(|parent| self.expr(parent));
        for member in &class.body {
            self.member(member);
        }
        self.class = outer;
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        if constructor.body.is_some() {
            let name = self.member_name("constructor");
            self.function_at(constructor.span, Some(name));
            walk::walk_constructor(self, constructor);
        }
    }

    fn ts_type(&mut self, _ty: &'a TsType) {}
}

impl Finder<'_> {
    fn arrow_body(&mut self, arrow: &ArrowExpr) {
        if let ArrowFunctionBody::Expr(value) = &*arrow.body {
            self.statement(bare(value).span());
        }
    }

    fn member<'a>(&mut self, member: &'a ClassMember)
    where
        Self: Visit<'a>,
    {
        let of_kind = |kind: MethodKind, name: String| match kind {
            MethodKind::Method => name,
            MethodKind::Getter => format!("get {name}"),
            MethodKind::Setter => format!("set {name}"),
        };
        match member {
            ClassMember::Constructor(constructor) => self.constructor(constructor),
            ClassMember::Method(method) => {
                let name = key_name(&method.key).map(|key| of_kind(method.kind, self.member_name(&key)));
                self.named(name, |finder| finder.function(&method.function));
            }
            ClassMember::PrivateMethod(method) => {
                let key = format!("#{}", method.key.name);
                let key = self.rewritten.map_or(&*key, |text| text.written_name(&key));
                let name = of_kind(method.kind, self.member_name(key));
                self.named(Some(name), |finder| finder.function(&method.function));
            }
            ClassMember::ClassProp(property) => {
                let name = key_name(&property.key).map(|key| self.member_name(&key));
                self.named(name, |finder| property.value.iter().for_each(|value| finder.expr(value)));
            }
            ClassMember::PrivateProp(property) => {
                let name = self.member_name(&format!("#{}", property.key.name));
                self.named(Some(name), |finder| property.value.iter().for_each(|value| finder.expr(value)));
            }
            ClassMember::StaticBlock(block) => block.body.stmts.iter().for_each(|stmt| self.stmt(stmt)),
            ClassMember::AutoAccessor(accessor) => accessor.value.iter().for_each(|value| self.expr(value)),
            ClassMember::TsIndexSignature(_) | ClassMember::Empty(_) => {}
        }
    }
}
