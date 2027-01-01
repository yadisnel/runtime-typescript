//! A module of the program as JavaScript: without its types, with its elements as calls, its enums as objects and its
//! operators on native numbers as `numbers` writes them.

use std::collections::HashMap;

use rtc_swc::ast::{
    AssignExpr, AssignTarget, BindingIdent, CallExpr, Callee, Class, ClassMember, Constructor, Decl, Expr, Function,
    Ident, Import, ImportPhase, Lit, Module, ModuleItem, OptChainBase, ParamOrTsParamProp, Pat, Prop, PropOrSpread,
    SimpleAssignTarget, Stmt, ThisExpr, TsParamPropParam, UnaryOp, VarDeclOrExpr,
};
use rtc_swc::common::{DUMMY_SP, Span, Spanned};
use rtc_syntax::walk_mut::{Change, change_module};
use rtc_types::intern::Interner;
use rtc_types::ir::Program;
use rtc_types::numeric::Native;

use crate::facts::{Facts, Numeric, Operands, is_of_ui, node, operator_of};
use crate::jsx::Elements;
use crate::numbers::{self, Numbers};
use crate::{enums, hmr, tree};

/// Something of the code of an island that a browser cannot run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The file of the program.
    pub file: usize,
    /// Its place there.
    pub span: Span,
    /// Its code.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
}

/// The code of a [`Problem`] of a construct without an equal in the browser.
pub const NOT_IN_BROWSER: &str = "ui::not-in-browser";

/// The global that runs a function in the build.
const COMPTIME: &str = "comptime";
/// The function that makes an island, and the modules that it is of.
const ISLAND: &str = "island";
pub(crate) const UI: &str = "rt:ui";

/// The module of `file` as JavaScript, whose imports and exports are still those of the program. `messages` are the names
/// of those that its calls make. One that is hot keeps its signals when `rt dev` changes its code.
pub(crate) fn module(
    (program, types): (&Program, &mut Interner),
    file: usize,
    messages: &HashMap<(usize, Span), String>,
    (is_release, is_hot): (bool, bool),
) -> (Module, Vec<Problem>) {
    let facts = crate::facts::read(program, types, file);
    let Some(module) = program.module(file) else { return (Module::default(), Vec::new()) };
    let mut ast = module.ast.clone();
    if is_hot {
        hmr::keep(program, types, file, &mut ast);
    }
    let mut emit = Emit {
        program: Some(program),
        file,
        facts: &facts,
        numbers: Numbers { is_release },
        elements: Elements::new(&facts.spreads),
        messages: Some(messages),
        problems: Vec::new(),
    };
    change_module(&mut ast, &mut emit);
    (ast, emit.problems)
}

/// `ast` without its types: a module of the runtime, whose operators are already those of JavaScript.
pub(crate) fn plain(mut ast: Module, is_release: bool) -> Module {
    let facts = Facts::default();
    let mut emit = Emit {
        program: None,
        file: 0,
        facts: &facts,
        numbers: Numbers { is_release: true },
        elements: Elements::new(&facts.spreads),
        messages: None,
        problems: Vec::new(),
    };
    change_module(&mut ast, &mut emit);
    change_module(&mut ast, &mut Known { is_development: !is_release });
    ast.body.retain(|item| !matches!(item, ModuleItem::Stmt(stmt) if never_runs(stmt)));
    ast
}

/// The names of `std/ui/client/dom.ts` that are not of the browser: `import(url)`, and whether the build is of the
/// development mode.
const IMPORT: &str = "importModule";
const IS_DEVELOPMENT: &str = "isDevelopment";

/// Writes what the runtime asks of the build, and leaves out the code that this one never runs.
struct Known {
    is_development: bool,
}

/// The value of a condition that does not change.
fn known(test: &Expr) -> Option<bool> {
    match test {
        Expr::Lit(Lit::Bool(value)) => Some(value.value),
        Expr::Paren(paren) => known(&paren.expr),
        _ => None,
    }
}

/// Whether `stmt` is an `if` without `else` whose condition is never met.
fn never_runs(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::If(of) if of.alt.is_none() && known(&of.test) == Some(false))
}

impl Change for Known {
    fn expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Ident(name) if &*name.sym == IS_DEVELOPMENT => *expr = tree::truth(self.is_development),
            Expr::Call(call) => {
                if matches!(&call.callee, Callee::Expr(callee) if matches!(callee.as_ref(), Expr::Ident(name) if &*name.sym == IMPORT))
                {
                    call.callee = Callee::Import(Import { span: call.span, phase: ImportPhase::Evaluation });
                }
            }
            Expr::Cond(cond) => {
                if let Some(is_met) = known(&cond.test) {
                    *expr = std::mem::take(if is_met { &mut *cond.cons } else { &mut *cond.alt });
                }
            }
            _ => {}
        }
    }

    fn statements(&mut self, stmts: &mut Vec<Stmt>) {
        stmts.retain(|stmt| !never_runs(stmt));
    }
}

struct Emit<'p> {
    /// The program, none for a module of the runtime.
    program: Option<&'p Program>,
    file: usize,
    facts: &'p Facts,
    numbers: Numbers,
    elements: Elements<'p>,
    messages: Option<&'p HashMap<(usize, Span), String>>,
    problems: Vec<Problem>,
}

impl Change for Emit<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        let at = node(expr);
        if let Some(constant) = self.facts.literals.get(&at) {
            *expr = numbers::constant(*constant);
        } else {
            self.untyped(expr);
            self.operator(expr);
        }
        if self.facts.shortened.contains(&at) {
            *expr = tree::runtime("short", vec![std::mem::take(expr)]);
        }
        if let Some(is_sure) = self.facts.widened.get(&at) {
            *expr = numbers::widened(std::mem::take(expr), *is_sure);
        }
        if let Some(of) = self.facts.integers.get(&at) {
            self.operation(expr, *of);
        }
    }

    fn decl(&mut self, decl: &mut Decl) -> Vec<Stmt> {
        match decl {
            Decl::Var(var) => var.decls.iter_mut().for_each(|declarator| declarator.definite = false),
            Decl::Class(class) => class.class.is_abstract = false,
            Decl::Using(using) => self.missing(using.span, "`using`"),
            Decl::TsEnum(of) if !of.declare => {
                let Some(program) = self.program else { return Vec::new() };
                let (made, after) = enums::object(program, self.file, of);
                *decl = made;
                return after;
            }
            _ => {}
        }
        Vec::new()
    }

    fn before_statement(&mut self, stmt: &mut Stmt) {
        // Nobody reads the value, so the one before is not needed.
        let updated = match stmt {
            Stmt::Expr(of) => Some(&mut of.expr),
            Stmt::For(looping) => {
                if let Some(VarDeclOrExpr::UsingDecl(using)) = &looping.init {
                    let span = using.span;
                    self.missing(span, "`using`");
                }
                looping.update.as_mut()
            }
            _ => None,
        };
        if let Some(Expr::Update(update)) = updated.map(AsMut::as_mut) {
            update.prefix = true;
        }
    }

    fn statements(&mut self, stmts: &mut Vec<Stmt>) {
        stmts.retain(|stmt| !is_only_type(stmt));
    }

    fn pat(&mut self, pat: &mut Pat) {
        match pat {
            Pat::Ident(name) => {
                name.type_ann = None;
                name.id.optional = false;
            }
            Pat::Array(array) => (array.type_ann, array.optional) = (None, false),
            Pat::Object(object) => (object.type_ann, object.optional) = (None, false),
            Pat::Rest(rest) => rest.type_ann = None,
            Pat::Assign(_) | Pat::Invalid(_) | Pat::Expr(_) => {}
        }
    }

    fn function(&mut self, function: &mut Function) {
        (function.type_params, function.return_type, function.this_param) = (None, None, None);
    }

    fn class(&mut self, class: &mut Class) {
        if let Some(decorator) = class.decorators.first() {
            self.missing(decorator.span, "a decorator");
        }
        (class.type_params, class.super_type_params, class.is_abstract) = (None, None, false);
        class.implements.clear();
        class.body.retain_mut(|member| self.keeps_member(member));
    }
}

impl Emit<'_> {
    fn missing(&mut self, span: Span, what: &str) {
        let message = format!("An island cannot use {what}, which its browser may not have.");
        self.problems.push(Problem { file: self.file, span, code: NOT_IN_BROWSER, message });
    }

    /// Whether `call` is one of `island` of `rt:ui`.
    fn makes_island(&self, call: &CallExpr) -> bool {
        self.program.is_some_and(|program| is_of_ui(program, self.file, call, &[ISLAND]))
    }

    /// Makes `expr`, the name of an operation of `rt:num`, a call that gives the one of the type `of`.
    fn operation(&mut self, expr: &mut Expr, of: Option<Native>) {
        let Some(of) = of else {
            let message = "An island cannot use an operation of `rt:num` here, where the type of its integers is not \
                           known: name it in the call."
                .to_owned();
            self.problems.push(Problem { file: self.file, span: expr.span(), code: NOT_IN_BROWSER, message });
            return;
        };
        *expr = tree::call(std::mem::take(expr), vec![tree::text(of.name())]);
    }

    /// Takes the types out of `expr`.
    fn untyped(&mut self, expr: &mut Expr) {
        let inside = match expr {
            Expr::TsAs(e) => &mut e.expr,
            Expr::TsTypeAssertion(e) => &mut e.expr,
            Expr::TsSatisfies(e) => &mut e.expr,
            Expr::TsConstAssertion(e) => &mut e.expr,
            Expr::TsInstantiation(e) => &mut e.expr,
            Expr::TsNonNull(e) => {
                *expr = tree::runtime("present", vec![std::mem::take(&mut *e.expr)]);
                return;
            }
            Expr::Call(call) => return self.call(call),
            Expr::New(new) => {
                new.type_args = None;
                return;
            }
            Expr::TaggedTpl(tagged) => {
                tagged.type_params = None;
                return;
            }
            Expr::OptChain(chain) => {
                if let OptChainBase::Call(call) = chain.base.as_mut() {
                    call.type_args = None;
                }
                return;
            }
            Expr::Arrow(arrow) => {
                (arrow.type_params, arrow.return_type) = (None, None);
                return;
            }
            Expr::JSXElement(element) => {
                *expr = self.elements.element(element);
                return;
            }
            Expr::JSXFragment(fragment) => {
                *expr = self.elements.fragment(fragment);
                return;
            }
            Expr::Object(object) => {
                object.props.iter_mut().for_each(|prop| self.shorthand(prop));
                return;
            }
            _ => return,
        };
        *expr = std::mem::take(&mut **inside);
    }

    /// A call without its types. The addresses of `href` and the messages of `rt:i18n` are others in the browser.
    fn call(&self, call: &mut CallExpr) {
        call.type_args = None;
        if let (Callee::Expr(callee), Some(program)) = (&mut call.callee, self.program)
            && let Expr::Ident(name) = callee.as_mut()
            && &*name.sym == COMPTIME
            && program.symbol_of(self.file, name).is_none_or(|symbol| program.symbols[symbol].file != self.file)
        {
            // The browser has nothing with this name, and the linker says so when an island needs it.
            name.sym = format!("@{COMPTIME}").into();
        }
        if let Some(given) = self.facts.addresses.get(&call.span) {
            call.args = tree::given(given.clone());
        }
        if let Some(name) = self.messages.and_then(|messages| messages.get(&(self.file, call.span))) {
            call.args = tree::given(vec![tree::text(name)]);
        }
    }

    /// `{ count }`, where the `count` that goes in is another one.
    fn shorthand(&self, prop: &mut PropOrSpread) {
        let PropOrSpread::Prop(of) = prop else { return };
        let Prop::Shorthand(name) = of.as_ref() else { return };
        let value = Expr::Ident(name.clone());
        let at = node(&value);
        if let Some(is_sure) = self.facts.widened.get(&at) {
            *prop = tree::property(&name.sym, numbers::widened(value, *is_sure));
        } else if self.facts.shortened.contains(&at) {
            *prop = tree::property(&name.sym, tree::runtime("short", vec![value]));
        }
    }

    fn operator(&mut self, expr: &mut Expr) {
        let operands = self.facts.operands.get(&expr.span()).copied().unwrap_or_default();
        *expr = match std::mem::take(expr) {
            Expr::Bin(binary) if self.facts.mixed.contains(&binary.span) => {
                let same = tree::runtime("same", vec![*binary.left, *binary.right]);
                let is_not = binary.op == rtc_swc::ast::BinaryOp::NotEqEq;
                if is_not { tree::unary(UnaryOp::Bang, same) } else { same }
            }
            Expr::Bin(mut binary) => match self.numbers.binary(binary.op, operands, *binary.left, *binary.right) {
                Ok(made) => made,
                Err(parts) => {
                    let [left, right] = *parts;
                    (binary.left, binary.right) = (Box::new(left), Box::new(right));
                    Expr::Bin(binary)
                }
            },
            Expr::Unary(unary) if self.facts.kinds.contains(&unary.span) => tree::runtime("kind", vec![*unary.arg]),
            Expr::Unary(mut unary) => match self.numbers.unary(unary.op, operands.left, *unary.arg) {
                Ok(made) => made,
                Err(arg) => {
                    unary.arg = Box::new(arg);
                    Expr::Unary(unary)
                }
            },
            Expr::Update(update) => match (operands.left, place(&update.arg)) {
                (Some(Numeric::Native(native)), Some(target)) => {
                    self.numbers.update(update.op, native, target, !update.prefix)
                }
                _ => Expr::Update(update),
            },
            Expr::Assign(assign) => self.assignment(assign, operands),
            member @ Expr::Member(_) => {
                self.program.and_then(|program| enums::constant(program, self.file, &member)).unwrap_or(member)
            }
            Expr::Call(mut call) if self.makes_island(&call) => {
                // An island inside another one is a component of it.
                call.args.truncate(1);
                call.args.pop().map_or_else(Expr::default, |component| *component.expr)
            }
            other => other,
        };
    }

    fn assignment(&mut self, mut assign: AssignExpr, operands: Operands) -> Expr {
        assign.left = untyped_target(assign.left);
        if assign.op == rtc_swc::ast::AssignOp::Assign || !self.facts.operands.contains_key(&assign.span) {
            return Expr::Assign(assign);
        }
        match self.numbers.compound(operator_of(assign.op), operands, assign.left, *assign.right) {
            Ok(made) => made,
            Err(parts) => {
                let (left, right) = *parts;
                (assign.left, assign.right) = (left, Box::new(right));
                Expr::Assign(assign)
            }
        }
    }

    /// Takes the types out of a member of a class, and says whether anything is left.
    fn keeps_member(&mut self, member: &mut ClassMember) -> bool {
        match member {
            ClassMember::TsIndexSignature(_) | ClassMember::Empty(_) => false,
            ClassMember::Constructor(constructor) => {
                assign_parameters(constructor);
                constructor.accessibility = None;
                constructor.body.is_some()
            }
            ClassMember::Method(method) => {
                (method.accessibility, method.is_optional, method.is_override) = (None, false, false);
                method.function.body.is_some()
            }
            ClassMember::PrivateMethod(method) => {
                (method.accessibility, method.is_optional, method.is_override) = (None, false, false);
                method.function.body.is_some()
            }
            ClassMember::ClassProp(prop) => {
                (prop.type_ann, prop.accessibility, prop.is_optional) = (None, None, false);
                (prop.is_override, prop.readonly, prop.definite) = (false, false, false);
                !prop.declare && !prop.is_abstract
            }
            ClassMember::PrivateProp(prop) => {
                (prop.type_ann, prop.accessibility, prop.is_optional) = (None, None, false);
                (prop.is_override, prop.readonly, prop.definite) = (false, false, false);
                true
            }
            ClassMember::AutoAccessor(accessor) => {
                self.missing(accessor.span, "an `accessor`");
                true
            }
            ClassMember::StaticBlock(_) => true,
        }
    }
}

/// The place that `expr` names.
fn place(expr: &Expr) -> Option<AssignTarget> {
    let target = match expr {
        Expr::Paren(paren) => return place(&paren.expr),
        Expr::Ident(name) => SimpleAssignTarget::Ident(name.clone().into()),
        Expr::Member(member) => SimpleAssignTarget::Member(member.clone()),
        _ => return None,
    };
    Some(AssignTarget::Simple(target))
}

/// The place that a target in parentheses or with a type names.
fn untyped_target(target: AssignTarget) -> AssignTarget {
    let AssignTarget::Simple(simple) = &target else { return target };
    let inside = match simple {
        SimpleAssignTarget::Paren(e) => &e.expr,
        SimpleAssignTarget::TsAs(e) => &e.expr,
        SimpleAssignTarget::TsSatisfies(e) => &e.expr,
        SimpleAssignTarget::TsNonNull(e) => &e.expr,
        SimpleAssignTarget::TsTypeAssertion(e) => &e.expr,
        _ => return target,
    };
    place(inside).unwrap_or(target)
}

/// Whether a statement leaves nothing in JavaScript.
pub(crate) fn is_only_type(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty(_) => true,
        Stmt::Decl(decl) => declares_only_type(decl),
        _ => false,
    }
}

pub(crate) fn declares_only_type(decl: &Decl) -> bool {
    match decl {
        Decl::TsInterface(_) | Decl::TsTypeAlias(_) | Decl::TsEnum(_) | Decl::TsModule(_) => true,
        Decl::Fn(function) => function.declare || function.function.body.is_none(),
        Decl::Class(class) => class.declare,
        Decl::Var(var) => var.declare || var.decls.is_empty(),
        Decl::Using(_) => false,
    }
}

/// Writes `this.name = name` for each parameter of `constructor` that declares a property.
fn assign_parameters(constructor: &mut Constructor) {
    let mut assigned = Vec::new();
    for param in &mut constructor.params {
        let ParamOrTsParamProp::TsParamProp(prop) = param else { continue };
        let pat = match &prop.param {
            TsParamPropParam::Ident(name) => {
                let id = Ident { optional: false, ..name.id.clone() };
                Pat::Ident(BindingIdent { id, type_ann: None })
            }
            TsParamPropParam::Assign(assign) => Pat::Assign(assign.clone()),
        };
        let Some(id) = name_of(&pat) else { continue };
        let Expr::Member(target) = tree::member(Expr::This(ThisExpr { span: DUMMY_SP }), &id.sym) else { continue };
        let target = AssignTarget::Simple(SimpleAssignTarget::Member(target));
        assigned.push(tree::statement(tree::assign(target, Expr::Ident(id.clone()))));
        *param = ParamOrTsParamProp::Param(pat.into());
    }
    let Some(body) = constructor.body.as_mut().filter(|_| !assigned.is_empty()) else { return };
    let at = body.stmts.iter().position(is_super_call).map_or(0, |at| at + 1);
    body.stmts.splice(at..at, assigned);
}

/// The name that a parameter with a property declares.
fn name_of(pat: &Pat) -> Option<&Ident> {
    match pat {
        Pat::Ident(name) => Some(&name.id),
        Pat::Assign(assign) => name_of(&assign.left),
        _ => None,
    }
}

fn is_super_call(stmt: &Stmt) -> bool {
    let Stmt::Expr(of) = stmt else { return false };
    matches!(of.expr.as_ref(), Expr::Call(call) if matches!(call.callee, Callee::Super(_)))
}
