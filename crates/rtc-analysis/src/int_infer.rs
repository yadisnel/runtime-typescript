//! Integer inference: a `number` variable is held as `i64` when every value it takes is an
//! integer within ±(2^53 − 1), never `-0` nor `NaN`. The proof is an interval for each variable, the join of all its
//! definitions; a counter that a loop bounds takes its interval from the bound. An operation on the variable that
//! can give anything else converts it first, so the choice is never observed.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, BinaryOp, Callee, Decl, Expr, Lit, MemberExpr, Pat, SimpleAssignTarget, Stmt,
    UnaryOp, UpdateOp, VarDecl, VarDeclOrExpr,
};
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;
use rtc_types::walk::{Visit, walk_expr, walk_stmt};

use crate::model::{Body, FunctionId, Model, Named, member_name, peel};
use crate::parallel::{Workers, in_parallel};
use crate::stale::Stale;
use crate::uses::NameUse;

/// The largest integer a `number` holds with every smaller one.
const MAX_SAFE: i128 = (1 << 53) - 1;
/// The most elements of an array, or UTF-16 units of a string.
const MAX_LENGTH: i128 = (1 << 32) - 1;
/// How often the intervals of a function are computed before one that still grows is given up.
const MAX_ROUNDS: usize = 16;

/// How a variable is known to hold integers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Proof {
    /// Every value it takes is written as a literal.
    Literal,
    /// It counts in a loop whose test bounds it.
    Induction,
    /// What it takes is made of integers in range.
    Range,
}

/// The variables held as `i64`; every other `number` is `f64`.
pub type Integers = BTreeMap<SymbolId, Proof>;

/// The integer variables of the program; `workers` reads the functions.
#[must_use]
pub fn infer(model: &Model<'_>, stale: &Stale, workers: &dyn Workers) -> Integers {
    let captured = assigned_by_closures(model);
    let found = in_parallel(workers, model.functions.len(), |id| definitions(model, id, &captured));
    let mut definitions = Definitions::default();
    for one in found {
        definitions.by_symbol.extend(one.by_symbol);
        definitions.unknown.extend(one.unknown);
        definitions.depths.extend(one.depths);
    }
    solve(model, stale, &definitions)
}

/// The variables a function other than their own assigns: their definitions do not run in the order of one body.
fn assigned_by_closures(model: &Model<'_>) -> BTreeSet<SymbolId> {
    let mut out = BTreeSet::new();
    for (id, uses) in model.uses.iter().enumerate() {
        let written = uses.names.iter().filter(|(_, how)| *how == NameUse::Written);
        out.extend(written.map(|(s, _)| *s).filter(|s| model.owner(*s) != Some(id)));
    }
    out
}

/// An inclusive range of integers without `-0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Interval {
    low: i128,
    high: i128,
}

impl Interval {
    /// The interval, unless a value of it is out of the safe range.
    fn new(low: i128, high: i128) -> Option<Self> {
        (low >= -MAX_SAFE && high <= MAX_SAFE).then_some(Self { low, high })
    }

    fn join(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }

    fn has_zero(self) -> bool {
        self.low <= 0 && self.high >= 0
    }
}

/// What a variable is given at one place.
#[derive(Clone, Debug)]
enum Definition<'p> {
    /// The value of an expression.
    Value(usize, &'p Expr),
    /// Its value and a constant.
    Step(i128),
    /// Its value plus another, or minus it with `true`, outside every loop its declaration is outside of.
    Once(usize, &'p Expr, bool),
    /// Its value and another, with an operator.
    Operator(usize, BinaryOp, &'p Expr),
    /// The test of a loop around a step passed: its value is on this side of the bound.
    Below(usize, &'p Expr, bool),
    /// The same from above.
    Above(usize, &'p Expr, bool),
}

#[derive(Default)]
struct Definitions<'p> {
    by_symbol: HashMap<SymbolId, Vec<Definition<'p>>>,
    unknown: BTreeSet<SymbolId>,
    /// The variables a declaration of a body gives, with the number of loops around it. A parameter is not here: it
    /// comes with any value.
    depths: HashMap<SymbolId, usize>,
    /// How many of the places that write each variable were read.
    writes: HashMap<SymbolId, usize>,
}

struct Collector<'m, 'p> {
    model: &'m Model<'p>,
    file: usize,
    captured: &'m BTreeSet<SymbolId>,
    found: Definitions<'p>,
    /// The tests of the loops around, inner ones last.
    tests: Vec<LoopTest<'p>>,
}

/// The test of a loop, if it has one.
#[derive(Clone, Copy)]
struct LoopTest<'p>(Option<&'p Expr>);

fn definitions<'p>(model: &Model<'p>, id: FunctionId, captured: &BTreeSet<SymbolId>) -> Definitions<'p> {
    let info = &model.functions[id];
    let mut collector =
        Collector { model, file: info.node.file, captured, found: Definitions::default(), tests: Vec::new() };
    match info.body {
        Body::Module(module) => rtc_types::walk::walk_module(&mut collector, module),
        Body::Block(stmts) => stmts.iter().for_each(|s| collector.stmt(s)),
        Body::Expr(expr) => collector.expr(expr),
        Body::Class(class) => {
            class.body.iter().filter_map(crate::collect::instance_initializer).for_each(|e| collector.expr(e));
            for member in &class.body {
                if let rtc_swc::ast::ClassMember::Constructor(constructor) = member {
                    constructor.body.iter().flat_map(|b| &b.stmts).for_each(|s| collector.stmt(s));
                }
            }
        }
    }
    let mut found = collector.found;
    // A place that was not read (a pattern, a static block, the default of a parameter) may give any value.
    let mut left: BTreeMap<SymbolId, usize> = BTreeMap::new();
    for (symbol, _) in model.uses[id].names.iter().filter(|(_, how)| *how == NameUse::Written) {
        *left.entry(*symbol).or_default() += 1;
    }
    let missed = left.into_iter().filter(|(symbol, count)| found.writes.get(symbol) != Some(count));
    found.unknown.extend(missed.map(|(symbol, _)| symbol).collect::<Vec<_>>());
    found
}

impl<'p> Collector<'_, 'p> {
    fn define(&mut self, symbol: SymbolId, definition: Definition<'p>) {
        self.found.by_symbol.entry(symbol).or_default().push(definition);
    }

    fn variables(&mut self, var: &'p VarDecl) {
        for declarator in &var.decls {
            declarator.init.iter().for_each(|e| self.expr(e));
            let Pat::Ident(name) = &declarator.name else {
                self.pat(&declarator.name);
                continue;
            };
            let Some(symbol) = self.model.declared(self.file, &name.id) else { continue };
            if self.captured.contains(&symbol) {
                self.found.unknown.insert(symbol);
            }
            self.found.by_symbol.entry(symbol).or_default();
            self.found.depths.insert(symbol, self.tests.len());
            if let Some(init) = declarator.init.as_deref() {
                self.define(symbol, Definition::Value(self.file, init));
            }
        }
    }

    fn assignment(&mut self, assign: &'p AssignExpr) {
        let AssignTarget::Simple(SimpleAssignTarget::Ident(name)) = &assign.left else { return };
        let Some(symbol) = self.model.symbol(self.file, &name.id) else { return };
        *self.found.writes.entry(symbol).or_default() += 1;
        let operator = match assign.op {
            AssignOp::Assign => return self.assigned(symbol, &assign.right),
            AssignOp::AddAssign => BinaryOp::Add,
            AssignOp::SubAssign => BinaryOp::Sub,
            AssignOp::MulAssign => BinaryOp::Mul,
            AssignOp::ModAssign => BinaryOp::Mod,
            AssignOp::BitOrAssign => BinaryOp::BitOr,
            AssignOp::BitAndAssign => BinaryOp::BitAnd,
            AssignOp::BitXorAssign => BinaryOp::BitXor,
            AssignOp::LShiftAssign => BinaryOp::LShift,
            AssignOp::RShiftAssign => BinaryOp::RShift,
            AssignOp::ZeroFillRShiftAssign => BinaryOp::ZeroFillRShift,
            _ => {
                self.found.unknown.insert(symbol);
                return;
            }
        };
        self.operated(symbol, operator, &assign.right);
    }

    /// `v = value`, where `v = v + 1` is a step as `v += 1` is.
    fn assigned(&mut self, symbol: SymbolId, value: &'p Expr) {
        if let Expr::Bin(binary) = peel(value)
            && let Expr::Ident(left) = peel(&binary.left)
            && self.model.symbol(self.file, left) == Some(symbol)
        {
            return self.operated(symbol, binary.op, &binary.right);
        }
        self.define(symbol, Definition::Value(self.file, value));
    }

    fn operated(&mut self, symbol: SymbolId, operator: BinaryOp, right: &'p Expr) {
        match (operator, literal(right)) {
            (BinaryOp::Add, Some(step)) => self.step(symbol, step),
            (BinaryOp::Sub, Some(step)) => self.step(symbol, -step),
            (BinaryOp::Add, _) if self.around(symbol).is_none() => {
                self.define(symbol, Definition::Once(self.file, right, false));
            }
            (BinaryOp::Sub, _) if self.around(symbol).is_none() => {
                self.define(symbol, Definition::Once(self.file, right, true));
            }
            _ => self.define(symbol, Definition::Operator(self.file, operator, right)),
        }
    }

    /// The test of the innermost loop here, when the declaration of the variable is outside that loop.
    fn around(&self, symbol: SymbolId) -> Option<LoopTest<'p>> {
        let depth = self.found.depths.get(&symbol).copied().unwrap_or_default();
        self.tests.get(depth..).and_then(|inside| inside.last().copied())
    }

    /// The variable grows by `step`: once, or in a loop whose test must bound it on that side.
    fn step(&mut self, symbol: SymbolId, step: i128) {
        self.define(symbol, Definition::Step(step));
        let Some(LoopTest(test)) = self.around(symbol) else { return };
        let mut bounded = step == 0;
        let mut pending: Vec<&'p Expr> = test.into_iter().collect();
        while let Some(part) = pending.pop() {
            let Expr::Bin(binary) = peel(part) else { continue };
            if binary.op == BinaryOp::LogicalAnd {
                pending.extend([binary.left.as_ref(), binary.right.as_ref()]);
                continue;
            }
            if let Some(bound) = self.bound(symbol, binary) {
                bounded |= matches!((&bound, step > 0), (Definition::Below(..), true) | (Definition::Above(..), false));
                self.define(symbol, bound);
            }
        }
        if !bounded {
            self.found.unknown.insert(symbol);
        }
    }

    /// What the comparison `binary` says of the variable when it holds.
    fn bound(&self, symbol: SymbolId, binary: &'p rtc_swc::ast::BinExpr) -> Option<Definition<'p>> {
        let is_variable =
            |e: &Expr| matches!(peel(e), Expr::Ident(i) if self.model.symbol(self.file, i) == Some(symbol));
        let (other, below, strict) = match (binary.op, is_variable(&binary.left), is_variable(&binary.right)) {
            (BinaryOp::Lt, true, _) => (&binary.right, true, true),
            (BinaryOp::LtEq, true, _) => (&binary.right, true, false),
            (BinaryOp::Gt, true, _) => (&binary.right, false, true),
            (BinaryOp::GtEq, true, _) => (&binary.right, false, false),
            (BinaryOp::Gt, _, true) => (&binary.left, true, true),
            (BinaryOp::GtEq, _, true) => (&binary.left, true, false),
            (BinaryOp::Lt, _, true) => (&binary.left, false, true),
            (BinaryOp::LtEq, _, true) => (&binary.left, false, false),
            _ => return None,
        };
        let make = if below { Definition::Below } else { Definition::Above };
        Some(make(self.file, other, strict))
    }

    fn looping(&mut self, test: Option<&'p Expr>, walk: impl FnOnce(&mut Self)) {
        self.tests.push(LoopTest(test));
        walk(self);
        self.tests.pop();
    }
}

/// The integer a literal expression writes.
fn literal(expr: &Expr) -> Option<i128> {
    match peel(expr) {
        Expr::Lit(Lit::Num(number)) => integer(number.value),
        Expr::Unary(unary) if unary.op == UnaryOp::Minus => literal(&unary.arg).filter(|n| *n != 0).map(|n| -n),
        _ => None,
    }
}

/// `value` as an integer of the safe range that is not `-0`.
fn integer(value: f64) -> Option<i128> {
    if value.fract() != 0.0 || value.abs() > 9_007_199_254_740_991.0 || (value == 0.0 && value.is_sign_negative()) {
        return None;
    }
    // The text of an integer of this size is exact.
    format!("{value:.0}").parse().ok()
}

impl<'p> Visit<'p> for Collector<'_, 'p> {
    fn stmt(&mut self, stmt: &'p Stmt) {
        match stmt {
            Stmt::For(looping) => {
                match &looping.init {
                    Some(VarDeclOrExpr::VarDecl(var)) => self.variables(var),
                    Some(VarDeclOrExpr::UsingDecl(using)) => {
                        using.decls.iter().filter_map(|d| d.init.as_deref()).for_each(|e| self.expr(e));
                    }
                    Some(VarDeclOrExpr::Expr(e)) => self.expr(e),
                    None => {}
                }
                self.looping(looping.test.as_deref(), |c| {
                    looping.test.iter().chain(&looping.update).for_each(|e| c.expr(e));
                    c.stmt(&looping.body);
                });
            }
            Stmt::While(looping) => self.looping(Some(&looping.test), |c| {
                c.expr(&looping.test);
                c.stmt(&looping.body);
            }),
            Stmt::DoWhile(looping) => self.looping(Some(&looping.test), |c| {
                c.stmt(&looping.body);
                c.expr(&looping.test);
            }),
            Stmt::ForOf(looping) => {
                self.expr(&looping.right);
                self.looping(None, |c| c.stmt(&looping.body));
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn decl(&mut self, decl: &'p Decl) {
        // The bodies of functions and classes are functions of their own.
        if let Decl::Var(var) = decl {
            self.variables(var);
        }
    }

    fn function(&mut self, _: &'p rtc_swc::ast::Function) {}

    fn class(&mut self, _: &'p rtc_swc::ast::Class) {}

    fn expr(&mut self, expr: &'p Expr) {
        match expr {
            Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_) => return,
            Expr::Assign(assign) => self.assignment(assign),
            Expr::Update(update) => {
                if let Expr::Ident(name) = peel(&update.arg)
                    && let Some(symbol) = self.model.symbol(self.file, name)
                {
                    *self.found.writes.entry(symbol).or_default() += 1;
                    self.step(symbol, if update.op == UpdateOp::PlusPlus { 1 } else { -1 });
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

/// The intervals of the variables, computed together until they are stable; one that keeps growing has none, and
/// neither has what is made of it.
fn solve(model: &Model<'_>, stale: &Stale, definitions: &Definitions<'_>) -> Integers {
    let mut order: Vec<SymbolId> = definitions.by_symbol.keys().copied().collect();
    order.sort_unstable();
    let is_number = |symbol: &SymbolId| {
        let types = &model.program.types;
        types.members(model.program.symbols[*symbol].ty).iter().all(|m| is_numeric(types.get(*m)))
    };
    let mut refused: BTreeSet<SymbolId> = definitions.unknown.clone();
    refused.extend(order.iter().filter(|s| !definitions.depths.contains_key(s)));
    refused.extend(order.iter().filter(|s| !is_number(s) || (model.is_global(**s) && model.assigned.contains(s))));
    loop {
        let mut solver = Solver { model, stale, definitions, refused: &refused, intervals: HashMap::new() };
        let mut open: BTreeSet<SymbolId> = BTreeSet::new();
        for _ in 0..MAX_ROUNDS {
            open.clear();
            for symbol in order.iter().filter(|s| !refused.contains(s)) {
                let known = solver.intervals.get(symbol).copied();
                match solver.variable(known, &definitions.by_symbol[symbol]) {
                    Value::Integer(interval) if known == Some(interval) => {}
                    Value::Integer(interval) => {
                        solver.intervals.insert(*symbol, interval);
                        open.insert(*symbol);
                    }
                    Value::Unset => {}
                    Value::Other => {
                        open.insert(*symbol);
                        solver.failed(*symbol);
                    }
                }
            }
            if open.is_empty() {
                break;
            }
        }
        let failed: Vec<SymbolId> =
            open.iter().copied().chain(order.iter().copied().filter(|s| solver.has_failed(*s))).collect();
        if failed.is_empty() {
            let proved = order.iter().filter(|s| solver.intervals.contains_key(s) && !refused.contains(s));
            return proved.map(|s| (*s, proof(&definitions.by_symbol[s]))).collect();
        }
        refused.extend(failed);
    }
}

fn is_numeric(ty: &Type) -> bool {
    matches!(ty, Type::Number | Type::NumberLiteral(_) | Type::EnumMember { .. })
}

fn proof(definitions: &[Definition<'_>]) -> Proof {
    let is_literal = |d: &Definition<'_>| matches!(d, Definition::Value(_, value) if literal(value).is_some());
    if definitions.iter().any(|d| matches!(d, Definition::Below(..) | Definition::Above(..))) {
        Proof::Induction
    } else if definitions.iter().all(is_literal) {
        Proof::Literal
    } else {
        Proof::Range
    }
}

/// What an expression gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    /// Nothing yet: it reads a variable whose interval is not known.
    Unset,
    /// An integer of this interval.
    Integer(Interval),
    /// Maybe a fraction, `-0`, `NaN`, a value out of range, or no number.
    Other,
}

impl Value {
    fn between(low: i128, high: i128) -> Self {
        Interval::new(low, high).map_or(Value::Other, Value::Integer)
    }

    fn join(self, other: Self) -> Self {
        match (self, other) {
            (Value::Other, _) | (_, Value::Other) => Value::Other,
            (Value::Unset, value) | (value, Value::Unset) => value,
            (Value::Integer(a), Value::Integer(b)) => Value::Integer(a.join(b)),
        }
    }
}

struct Solver<'m, 'p> {
    model: &'m Model<'p>,
    stale: &'m Stale,
    definitions: &'m Definitions<'p>,
    refused: &'m BTreeSet<SymbolId>,
    intervals: HashMap<SymbolId, Interval>,
}

impl Solver<'_, '_> {
    fn failed(&mut self, symbol: SymbolId) {
        // An interval no variable has marks it until the next round of refusals.
        self.intervals.insert(symbol, FAILED);
    }

    fn has_failed(&self, symbol: SymbolId) -> bool {
        self.intervals.get(&symbol) == Some(&FAILED)
    }

    fn symbol(&self, symbol: SymbolId) -> Value {
        let is_followed = self.definitions.depths.contains_key(&symbol);
        if !is_followed || self.refused.contains(&symbol) || self.has_failed(symbol) {
            return Value::Other;
        }
        self.intervals.get(&symbol).map_or(Value::Unset, |i| Value::Integer(*i))
    }

    /// The interval of a variable, `known` before: the join of what it is given and of the bounds of its loops,
    /// widened by all its steps. Between two runs of a step in a loop the test of the loop passes, so each step adds
    /// at most once to a value given or tested. What an operator makes of the variable is given to it.
    fn variable(&self, known: Option<Interval>, definitions: &[Definition<'_>]) -> Value {
        let mut given = Value::Unset;
        let (mut up, mut down) = (0, 0);
        let (mut below, mut above) = (None, None);
        for definition in definitions {
            let value = match definition {
                Definition::Value(file, expr) => {
                    given = given.join(self.expr(*file, expr));
                    continue;
                }
                Definition::Operator(file, operator, right) => {
                    let before = known.map_or(Value::Unset, Value::Integer);
                    given = given.join(operate(*operator, before, self.expr(*file, right)));
                    continue;
                }
                Definition::Step(step) => Value::between(*step, *step),
                Definition::Once(file, value, _) => self.expr(*file, value),
                Definition::Below(file, bound, _) | Definition::Above(file, bound, _) => self.expr(*file, bound),
            };
            let Value::Integer(i) = value else {
                if value == Value::Other {
                    return Value::Other;
                }
                continue;
            };
            match definition {
                Definition::Below(_, _, strict) => below = below.max(Some(i.high - i128::from(*strict))),
                Definition::Above(_, _, strict) => {
                    let least = i.low + i128::from(*strict);
                    above = Some(above.map_or(least, |a: i128| a.min(least)));
                }
                Definition::Once(_, _, true) => {
                    up += (-i.low).max(0);
                    down += (-i.high).min(0);
                }
                _ => {
                    up += i.high.max(0);
                    down += i.low.min(0);
                }
            }
        }
        let Value::Integer(given) = given else { return given };
        let high = given.high.max(below.filter(|_| up > 0).unwrap_or(given.high)) + up;
        let low = given.low.min(above.filter(|_| down < 0).unwrap_or(given.low)) + down;
        Value::between(low, high)
    }

    fn expr(&self, file: usize, expr: &Expr) -> Value {
        match peel(expr) {
            Expr::Lit(Lit::Num(number)) => integer(number.value).map_or(Value::Other, |n| Value::between(n, n)),
            Expr::Ident(ident) => match self.model.symbol(file, ident) {
                Some(symbol) if self.model.owner(symbol).is_some() => match self.symbol(symbol) {
                    Value::Other => self.typed(file, expr),
                    value => value,
                },
                _ => self.typed(file, expr),
            },
            Expr::Unary(unary) => self.unary(file, unary),
            Expr::Bin(binary) => self.binary(file, binary),
            Expr::Cond(cond) => self.expr(file, &cond.cons).join(self.expr(file, &cond.alt)),
            Expr::Seq(seq) => seq.exprs.last().map_or(Value::Other, |last| self.expr(file, last)),
            Expr::Assign(assign) if assign.op == AssignOp::Assign => self.expr(file, &assign.right),
            Expr::Member(member) => self.member(file, member).unwrap_or_else(|| self.typed(file, expr)),
            Expr::Call(call) => match &call.callee {
                Callee::Expr(callee) => self.call(file, callee, &call.args).unwrap_or_else(|| self.typed(file, expr)),
                _ => Value::Other,
            },
            _ => self.typed(file, expr),
        }
    }

    /// The values the type of an expression allows, when it is made of literals.
    fn typed(&self, file: usize, expr: &Expr) -> Value {
        let types = &self.model.program.types;
        let Some(ty) = self.model.program.type_of(file, expr) else { return Value::Other };
        let mut value = Value::Unset;
        for member in types.members(ty) {
            value = value.join(self.typed_member(member));
        }
        if value == Value::Unset { Value::Other } else { value }
    }

    fn typed_member(&self, member: TypeId) -> Value {
        match self.model.program.types.get(member) {
            // What held it may hold another number since.
            Type::NumberLiteral(bits) if self.stale.loses_number(*bits) => Value::Other,
            // A test `n === 0` gives `n` the type `0` when it is `-0` too.
            Type::NumberLiteral(bits) => {
                integer(f64::from_bits(*bits)).filter(|n| *n != 0).map_or(Value::Other, |n| Value::between(n, n))
            }
            Type::EnumMember { value, .. } => self.typed_member(*value),
            _ => Value::Other,
        }
    }

    fn unary(&self, file: usize, unary: &rtc_swc::ast::UnaryExpr) -> Value {
        match (unary.op, self.expr(file, &unary.arg)) {
            (UnaryOp::Plus, value) => value,
            (UnaryOp::Tilde, _) if self.is_number(file, &unary.arg) => INT32,
            (UnaryOp::Minus, Value::Integer(i)) if !i.has_zero() => Value::between(-i.high, -i.low),
            (UnaryOp::Minus, Value::Unset) => Value::Unset,
            _ => Value::Other,
        }
    }

    fn is_number(&self, file: usize, expr: &Expr) -> bool {
        let types = &self.model.program.types;
        let Some(ty) = self.model.program.type_of(file, expr) else { return false };
        types.members(ty).iter().all(|m| is_numeric(types.get(*m)))
    }

    fn binary(&self, file: usize, binary: &rtc_swc::ast::BinExpr) -> Value {
        let (left, right) = (self.expr(file, &binary.left), self.expr(file, &binary.right));
        match binary.op {
            // `false && n` is `false`, and the type says so: what is left of the operand is a number.
            BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => {
                let left = if left == Value::Other { self.kept(file, &binary.left) } else { left };
                left.join(right)
            }
            _ if !self.is_number(file, &binary.left) || !self.is_number(file, &binary.right) => Value::Other,
            operator => operate(operator, left, right),
        }
    }

    /// What the left side of `||` gives when it is truthy: the right side of an `&&`.
    fn kept(&self, file: usize, left: &Expr) -> Value {
        match peel(left) {
            Expr::Bin(both) if both.op == BinaryOp::LogicalAnd => self.expr(file, &both.right),
            _ => Value::Other,
        }
    }

    fn member(&self, file: usize, member: &MemberExpr) -> Option<Value> {
        let types = &self.model.program.types;
        let is_length = member_name(&member.prop).is_some_and(|name| name == "length");
        let object = self.model.program.type_of(file, &member.obj)?;
        let has_length = types.members(object).iter().all(|m| {
            matches!(
                types.get(*m),
                Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::Template { .. } | Type::StringLiteral(_)
            )
        });
        (is_length && has_length).then(|| Value::between(0, MAX_LENGTH))
    }

    /// The calls of the library that give integers.
    fn call(&self, file: usize, callee: &Expr, arguments: &[rtc_swc::ast::ExprOrSpread]) -> Option<Value> {
        let finds = |name: &str| matches!(name, "indexOf" | "lastIndexOf" | "findIndex" | "findLastIndex");
        let found = || Value::between(-1, MAX_LENGTH);
        if let Expr::Ident(name) = peel(callee) {
            let member = match self.model.named_ident(file, name) {
                Named::Function(function) => self.model.core_member(function)?.to_owned(),
                // An operation of `Math` that the language core only passes on.
                Named::Native(native) => native.strip_prefix("math")?.to_ascii_lowercase(),
                _ => return None,
            };
            return if finds(&member) { Some(found()) } else { self.math(&member, file, arguments) };
        }
        let Expr::Member(member) = peel(callee) else { return None };
        let name = member_name(&member.prop)?;
        self.is_math(file, &member.obj).then(|| self.math(&name, file, arguments)).flatten()
    }

    fn is_math(&self, file: usize, object: &Expr) -> bool {
        matches!(peel(object), Expr::Ident(i) if &*i.sym == "Math" && self.model.program.symbol_of(file, i).is_none())
    }

    fn math(&self, name: &str, file: usize, arguments: &[rtc_swc::ast::ExprOrSpread]) -> Option<Value> {
        if !matches!(name, "min" | "max" | "floor" | "ceil" | "round" | "trunc" | "abs" | "sign") {
            return None;
        }
        if arguments.is_empty() || arguments.iter().any(|a| a.spread.is_some()) {
            return Some(Value::Other);
        }
        let values: Vec<Value> = arguments.iter().map(|a| self.expr(file, &a.expr)).collect();
        let joined = values.iter().copied().fold(Value::Unset, Value::join);
        let Value::Integer(i) = joined else { return Some(joined) };
        Some(match name {
            // An integer rounds to itself.
            "min" | "max" | "floor" | "ceil" | "round" | "trunc" => joined,
            "abs" => Value::between(
                if i.has_zero() { 0 } else { i.low.abs().min(i.high.abs()) },
                i.low.abs().max(i.high.abs()),
            ),
            "sign" => Value::between(-1, 1),
            _ => return None,
        })
    }
}

/// The interval of a variable whose proof failed.
const FAILED: Interval = Interval { low: 1, high: 0 };
/// What a bitwise operator on numbers gives, whatever they are.
const INT32: Value = Value::Integer(Interval { low: -(1 << 31), high: (1 << 31) - 1 });

/// `left operator right` on numbers.
fn operate(operator: BinaryOp, left: Value, right: Value) -> Value {
    match operator {
        BinaryOp::BitAnd => {
            // A mask that is not negative bounds the result.
            let masks = [left, right].into_iter().filter_map(|v| match v {
                Value::Integer(i) if i.low >= 0 && i.high < (1 << 31) => Some(i.high),
                _ => None,
            });
            return masks.min().map_or(INT32, |mask| Value::between(0, mask));
        }
        BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::LShift | BinaryOp::RShift => return INT32,
        BinaryOp::ZeroFillRShift => return Value::between(0, (1 << 32) - 1),
        _ => {}
    }
    let (a, b) = match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => (a, b),
        (Value::Other, _) | (_, Value::Other) => return Value::Other,
        _ => return Value::Unset,
    };
    match operator {
        BinaryOp::Add => Value::between(a.low + b.low, a.high + b.high),
        BinaryOp::Sub => Value::between(a.low - b.high, a.high - b.low),
        BinaryOp::Mul => {
            // Zero times a negative number is `-0`.
            if (a.has_zero() && b.low < 0) || (b.has_zero() && a.low < 0) {
                return Value::Other;
            }
            let ends = [a.low * b.low, a.low * b.high, a.high * b.low, a.high * b.high];
            let (low, high) = (ends.iter().min().copied(), ends.iter().max().copied());
            Value::between(low.unwrap_or_default(), high.unwrap_or_default())
        }
        // The remainder has the sign of the dividend, and a negative one that divides exactly leaves `-0`.
        BinaryOp::Mod if a.low >= 0 && !b.has_zero() => {
            Value::between(0, a.high.min(b.low.abs().max(b.high.abs()) - 1))
        }
        _ => Value::Other,
    }
}
