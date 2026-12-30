//! The parentheses of a tree. The emitter puts nodes inside others without a thought for them: this pass takes out the
//! ones that the program wrote and writes those that the grammar of JavaScript needs.

use rtc_swc::ast::{
    ArrowFunctionBody, AssignTarget, BinaryOp, Callee, Class, DefaultDecl, Expr, ExprOrSpread, Function, Lit, Module,
    ModuleDecl, ModuleItem, OptChainBase, ParenExpr, SimpleAssignTarget, Stmt, VarDeclOrExpr,
};
use rtc_swc::common::DUMMY_SP;
use rtc_syntax::walk_mut::{Change, change_expressions, change_module};

/// How tightly an expression holds together, from the loosest one.
const SEQUENCE: u8 = 0;
const ASSIGNMENT: u8 = 1;
const CONDITION: u8 = 2;
/// The first of the levels of the binary operators, which `BinaryOp::precedence` counts from 1.
const BINARY: u8 = 2;
const UNARY: u8 = 20;
const POSTFIX: u8 = 21;
/// `new f` without arguments, and a call: neither can be what `new` makes.
const CALL: u8 = 22;
const MEMBER: u8 = 23;
const PRIMARY: u8 = 24;

/// Writes the parentheses of `module` again.
pub(crate) fn write(module: &mut Module) {
    change_expressions(module, &mut |expr| {
        while let Expr::Paren(paren) = expr {
            *expr = std::mem::take(&mut paren.expr);
        }
    });
    change_module(module, &mut Parens);
    for item in &mut module.body {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) = item {
            at_least(ASSIGNMENT, &mut export.expr);
            if starts_statement(&export.expr) {
                wrap(&mut export.expr);
            }
        } else if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item
            && let DefaultDecl::Class(class) = &mut export.decl
        {
            heritage(&mut class.class);
        } else if let ModuleItem::Stmt(stmt) = item {
            statement(stmt);
        }
    }
}

fn level(expr: &Expr) -> u8 {
    match expr {
        Expr::Seq(_) => SEQUENCE,
        Expr::Assign(_) | Expr::Arrow(_) | Expr::Yield(_) => ASSIGNMENT,
        Expr::Cond(_) => CONDITION,
        Expr::Bin(binary) => BINARY + of_operator(binary.op),
        Expr::Unary(_) | Expr::Await(_) => UNARY,
        // It is written with its sign.
        Expr::Lit(Lit::Num(number)) if number.value.is_sign_negative() => UNARY,
        Expr::Lit(Lit::BigInt(long)) if long.value.to_string().starts_with('-') => UNARY,
        Expr::Update(_) => POSTFIX,
        Expr::Call(_) | Expr::OptChain(_) => CALL,
        Expr::New(new) if new.args.is_none() => CALL,
        Expr::Member(_) | Expr::New(_) | Expr::TaggedTpl(_) | Expr::SuperProp(_) | Expr::MetaProp(_) => MEMBER,
        _ => PRIMARY,
    }
}

/// `??` has the level of `||`, with which it does not mix.
fn of_operator(op: BinaryOp) -> u8 {
    if op == BinaryOp::NullishCoalescing { BinaryOp::LogicalOr.precedence() } else { op.precedence() }
}

fn wrap(expr: &mut Expr) {
    let inside = std::mem::take(expr);
    *expr = Expr::Paren(ParenExpr { span: DUMMY_SP, expr: Box::new(inside) });
}

fn at_least(least: u8, expr: &mut Expr) {
    if level(expr) < least {
        wrap(expr);
    }
}

fn elements(args: &mut [ExprOrSpread]) {
    for arg in args {
        at_least(ASSIGNMENT, &mut arg.expr);
    }
}

/// The object of a member, or what a call calls.
fn object(expr: &mut Expr) {
    // `a?.b` in parentheses ends its chain. A number would take the point as its own.
    let ends = matches!(expr, Expr::OptChain(_) | Expr::Lit(Lit::Num(_)));
    if ends || level(expr) < CALL || matches!(expr, Expr::New(new) if new.args.is_none()) {
        wrap(expr);
    }
}

/// The object of a chain with `?.`, which goes on with the one inside.
fn link(expr: &mut Expr) {
    if !matches!(expr, Expr::OptChain(_)) {
        object(expr);
    }
}

/// What `new` makes: a call inside would take its arguments.
fn made(expr: &mut Expr) {
    if level(expr) < MEMBER || has_call(expr) {
        wrap(expr);
    }
}

fn has_call(expr: &Expr) -> bool {
    match expr {
        Expr::Call(_) | Expr::OptChain(_) => true,
        Expr::Member(member) => has_call(&member.obj),
        Expr::TaggedTpl(tagged) => has_call(&tagged.tag),
        _ => false,
    }
}

fn operands(op: BinaryOp, left: &mut Expr, right: &mut Expr) {
    let own = BINARY + of_operator(op);
    let is_power = op == BinaryOp::Exp;
    at_least(if is_power { POSTFIX } else { own }, left);
    at_least(if is_power { own } else { own + 1 }, right);
    let mixes = |expr: &Expr| {
        let Expr::Bin(inside) = expr else { return false };
        let is_logical = matches!(inside.op, BinaryOp::LogicalOr | BinaryOp::LogicalAnd);
        let is_nullish = inside.op == BinaryOp::NullishCoalescing;
        op == BinaryOp::NullishCoalescing && is_logical
            || matches!(op, BinaryOp::LogicalOr | BinaryOp::LogicalAnd) && is_nullish
    };
    for side in [left, right] {
        if mixes(side) {
            wrap(side);
        }
    }
}

fn heritage(class: &mut Class) {
    if let Some(base) = &mut class.super_class {
        at_least(CALL, base);
    }
}

/// Whether the text of `expr` starts as a declaration or a block does.
fn starts_statement(expr: &Expr) -> bool {
    match expr {
        Expr::Object(_) | Expr::Fn(_) | Expr::Class(_) => true,
        // `let[` starts a declaration.
        Expr::Ident(name) => &*name.sym == "let",
        _ => first(expr).is_some_and(starts_statement),
    }
}

/// The part that the text of `expr` starts with.
fn first(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Bin(binary) => Some(&binary.left),
        Expr::Cond(cond) => Some(&cond.test),
        Expr::Member(member) => Some(&member.obj),
        Expr::TaggedTpl(tagged) => Some(&tagged.tag),
        Expr::Seq(sequence) => sequence.exprs.first().map(AsRef::as_ref),
        Expr::Update(update) if !update.prefix => Some(&update.arg),
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => Some(callee),
            _ => None,
        },
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(&member.obj),
            OptChainBase::Call(call) => Some(&call.callee),
        },
        Expr::Assign(assign) => match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => Some(&member.obj),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the assignment takes an object apart: its `{` starts a block.
fn takes_object(expr: &Expr) -> bool {
    match expr {
        Expr::Assign(assign) if matches!(&assign.left, AssignTarget::Pat(rtc_swc::ast::AssignTargetPat::Object(_))) => {
            true
        }
        _ => first(expr).is_some_and(takes_object),
    }
}

fn statement(stmt: &mut Stmt) {
    match stmt {
        Stmt::Expr(of) if starts_statement(&of.expr) || takes_object(&of.expr) => wrap(&mut of.expr),
        Stmt::If(branch) => {
            // The `else` would be of the inner `if`.
            if branch.alt.is_some() && ends_in_if(&branch.cons) {
                let inside = std::mem::take(&mut *branch.cons);
                *branch.cons = Stmt::Block(rtc_swc::ast::BlockStmt { stmts: vec![inside], ..Default::default() });
            }
            statement(&mut branch.cons);
            branch.alt.iter_mut().for_each(|stmt| statement(stmt));
        }
        Stmt::While(looping) => statement(&mut looping.body),
        Stmt::DoWhile(looping) => statement(&mut looping.body),
        Stmt::ForOf(looping) => {
            at_least(ASSIGNMENT, &mut looping.right);
            statement(&mut looping.body);
        }
        Stmt::ForIn(looping) => statement(&mut looping.body),
        Stmt::For(looping) => {
            if let Some(VarDeclOrExpr::VarDecl(var)) = &mut looping.init {
                // An `in` would make it a `for … in`.
                var.decls
                    .iter_mut()
                    .filter_map(|decl| decl.init.as_mut())
                    .filter(|init| has_in(init))
                    .for_each(|init| wrap(init));
            }
            statement(&mut looping.body);
        }
        Stmt::Labeled(labeled) => statement(&mut labeled.body),
        _ => {}
    }
}

fn ends_in_if(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::If(branch) => branch.alt.as_ref().is_none_or(|alt| ends_in_if(alt)),
        Stmt::While(looping) => ends_in_if(&looping.body),
        Stmt::ForOf(looping) => ends_in_if(&looping.body),
        Stmt::ForIn(looping) => ends_in_if(&looping.body),
        Stmt::For(looping) => ends_in_if(&looping.body),
        Stmt::Labeled(labeled) => ends_in_if(&labeled.body),
        _ => false,
    }
}

/// Whether `expr` may have an `in` that is in no parentheses.
fn has_in(expr: &Expr) -> bool {
    match expr {
        Expr::Bin(binary) => binary.op == BinaryOp::In || has_in(&binary.left) || has_in(&binary.right),
        Expr::Cond(cond) => has_in(&cond.test) || has_in(&cond.cons) || has_in(&cond.alt),
        Expr::Assign(assign) => has_in(&assign.right),
        Expr::Arrow(arrow) => matches!(arrow.body.as_ref(), ArrowFunctionBody::Expr(body) if has_in(body)),
        Expr::Unary(unary) => has_in(&unary.arg),
        _ => false,
    }
}

struct Parens;

impl Change for Parens {
    fn expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Bin(binary) => operands(binary.op, &mut binary.left, &mut binary.right),
            Expr::Unary(unary) => at_least(UNARY, &mut unary.arg),
            Expr::Update(update) => at_least(CALL, &mut update.arg),
            Expr::Await(wait) => at_least(UNARY, &mut wait.arg),
            Expr::Cond(cond) => {
                at_least(CONDITION + 1, &mut cond.test);
                at_least(ASSIGNMENT, &mut cond.cons);
                at_least(ASSIGNMENT, &mut cond.alt);
            }
            Expr::Assign(assign) => {
                if let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &mut assign.left {
                    object(&mut member.obj);
                }
                at_least(ASSIGNMENT, &mut assign.right);
            }
            Expr::Member(member) => object(&mut member.obj),
            Expr::Call(call) => {
                if let Callee::Expr(callee) = &mut call.callee {
                    object(callee);
                }
                elements(&mut call.args);
            }
            Expr::New(new) => {
                made(&mut new.callee);
                new.args.iter_mut().for_each(|args| elements(args));
            }
            Expr::TaggedTpl(tagged) => object(&mut tagged.tag),
            Expr::Array(array) => array.elems.iter_mut().flatten().for_each(|e| at_least(ASSIGNMENT, &mut e.expr)),
            Expr::Class(class) => heritage(&mut class.class),
            _ => rest(expr),
        }
    }

    fn decl(&mut self, decl: &mut rtc_swc::ast::Decl) -> Vec<Stmt> {
        match decl {
            rtc_swc::ast::Decl::Class(class) => heritage(&mut class.class),
            rtc_swc::ast::Decl::Var(var) => {
                var.decls.iter_mut().filter_map(|d| d.init.as_mut()).for_each(|init| at_least(ASSIGNMENT, init));
            }
            _ => {}
        }
        Vec::new()
    }

    fn statements(&mut self, stmts: &mut Vec<Stmt>) {
        stmts.iter_mut().for_each(statement);
    }

    fn pat(&mut self, pat: &mut rtc_swc::ast::Pat) {
        match pat {
            rtc_swc::ast::Pat::Assign(assign) => at_least(ASSIGNMENT, &mut assign.right),
            rtc_swc::ast::Pat::Object(object) => {
                for prop in &mut object.props {
                    if let rtc_swc::ast::ObjectPatProp::Assign(assign) = prop {
                        assign.value.iter_mut().for_each(|value| at_least(ASSIGNMENT, value));
                    }
                }
            }
            _ => {}
        }
    }

    fn function(&mut self, _function: &mut Function) {}

    fn class(&mut self, class: &mut Class) {
        for member in &mut class.body {
            let value = match member {
                rtc_swc::ast::ClassMember::ClassProp(prop) => &mut prop.value,
                rtc_swc::ast::ClassMember::PrivateProp(prop) => &mut prop.value,
                _ => continue,
            };
            if let Some(value) = value {
                at_least(ASSIGNMENT, value);
            }
        }
    }
}

fn rest(expr: &mut Expr) {
    match expr {
        Expr::Object(of) => {
            for prop in &mut of.props {
                match prop {
                    rtc_swc::ast::PropOrSpread::Spread(spread) => at_least(ASSIGNMENT, &mut spread.expr),
                    rtc_swc::ast::PropOrSpread::Prop(prop) => {
                        if let rtc_swc::ast::Prop::KeyValue(kv) = prop.as_mut() {
                            at_least(ASSIGNMENT, &mut kv.value);
                        }
                    }
                }
            }
        }
        Expr::Arrow(arrow) => {
            if let ArrowFunctionBody::Expr(body) = arrow.body.as_mut() {
                at_least(ASSIGNMENT, body);
                if first_is_object(body) {
                    wrap(body);
                }
            }
        }
        Expr::Yield(of) => of.arg.iter_mut().for_each(|arg| at_least(ASSIGNMENT, arg)),
        Expr::OptChain(chain) => match chain.base.as_mut() {
            OptChainBase::Member(member) => link(&mut member.obj),
            OptChainBase::Call(call) => {
                link(&mut call.callee);
                elements(&mut call.args);
            }
        },
        _ => {}
    }
}

/// Whether the text of the body of an arrow starts with the `{` of an object or of a pattern.
fn first_is_object(expr: &Expr) -> bool {
    matches!(expr, Expr::Object(_)) || takes_object(expr) || first(expr).is_some_and(first_is_object)
}
