//! Constant enum expressions, as the official compiler evaluates them: literals, templates,
//! unary and binary arithmetic, members declared before, members of other enums, and `const` names whose value is
//! one. A member whose initializer is not one is computed: a `const enum` may not have one (TS2474), its value must
//! be a number (TS18033), and the member after it needs an initializer (TS1061).

use rtc_swc::ast::{BinaryOp, Expr, Ident, Lit, MemberExpr, MemberProp, Pat, UnaryOp, VarDeclarator};

use crate::binder::{Checker, SymbolKind};
use crate::intern::{Interner, Type, TypeId, well_known};

/// How deep the values of `const` names are followed.
const CONSTANT_DEPTH: usize = 8;

/// The value of a constant enum expression.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Constant {
    Number(f64),
    Text(String),
}

impl Constant {
    /// The value as a template or a `+` with a string writes it.
    fn text(&self) -> String {
        match self {
            Constant::Text(text) => text.clone(),
            Constant::Number(n) => number_text(*n),
        }
    }
}

/// The members of an enum before the one whose value is asked for, each with its value when it is constant.
#[derive(Clone, Copy)]
pub(crate) struct Earlier<'a> {
    /// The name of the enum.
    pub of: &'a str,
    pub members: &'a [(String, Option<Constant>)],
}

impl Earlier<'_> {
    /// Those of an expression outside an enum.
    const NONE: Earlier<'static> = Earlier { of: "", members: &[] };

    fn value(&self, name: &str) -> Option<&Option<Constant>> {
        self.members.iter().find(|(member, _)| member == name).map(|(_, value)| value)
    }
}

impl Interner {
    /// The text a template makes of the value of a literal type or of a member of an enum.
    pub(crate) fn literal_text(&self, ty: TypeId) -> Option<String> {
        match self.get(ty) {
            Type::StringLiteral(text) => Some(text.clone()),
            Type::NumberLiteral(bits) => Some(number_text(f64::from_bits(*bits))),
            Type::BigIntLiteral(digits) => Some(digits.clone()),
            Type::BooleanLiteral(value) => Some(value.to_string()),
            Type::EnumMember { value, .. } => self.literal_text(*value),
            _ => None,
        }
    }
}

/// A number as JavaScript writes it in a string, which is also the name of the property that it is the key of.
#[must_use]
pub fn number_text(n: f64) -> String {
    rt_jsnum::number::to_string(n)
}

/// Whether `name` is the text of a number, as the name of a place of a list is: `"1"`, not `"01"`.
#[must_use]
pub fn is_number_name(name: &str) -> bool {
    name.parse::<f64>().is_ok_and(|number| number_text(number) == name)
}

/// A number as a 32-bit integer, as JavaScript's bitwise operators take it (ToInt32): its integer part modulo
/// 2^32, read as signed.
fn int32(n: f64) -> i32 {
    if !n.is_finite() {
        return 0;
    }
    // The remainder is a whole number below 2^32, which its decimal text spells exactly.
    let low = format!("{:.0}", n.trunc().rem_euclid(4_294_967_296.0));
    low.parse::<u32>().map_or(0, u32::cast_signed)
}

/// `left op right` on two numbers, `None` for an operator that is not arithmetic.
fn arithmetic(op: BinaryOp, left: f64, right: f64) -> Option<f64> {
    let shift = |n: f64| int32(n).cast_unsigned() & 31;
    Some(match op {
        BinaryOp::Add => left + right,
        BinaryOp::Sub => left - right,
        BinaryOp::Mul => left * right,
        BinaryOp::Div => left / right,
        BinaryOp::Mod => left % right,
        BinaryOp::Exp => rt_jsnum::number::power(left, right),
        BinaryOp::BitOr => f64::from(int32(left) | int32(right)),
        BinaryOp::BitAnd => f64::from(int32(left) & int32(right)),
        BinaryOp::BitXor => f64::from(int32(left) ^ int32(right)),
        BinaryOp::LShift => f64::from(int32(left).wrapping_shl(shift(right))),
        BinaryOp::RShift => f64::from(int32(left).wrapping_shr(shift(right))),
        BinaryOp::ZeroFillRShift => f64::from(int32(left).cast_unsigned().wrapping_shr(shift(right))),
        _ => return None,
    })
}

impl Checker {
    /// The value of an initializer that is a constant enum expression, with `earlier` the members of its enum
    /// declared before it; `None` for a computed one.
    pub(crate) fn enum_constant(&self, expr: &Expr, earlier: Earlier<'_>, depth: usize) -> Option<Constant> {
        match expr {
            Expr::Lit(Lit::Num(n)) => Some(Constant::Number(n.value)),
            Expr::Lit(Lit::Str(s)) => Some(Constant::Text(s.value.to_string_lossy().into_owned())),
            Expr::Paren(paren) => self.enum_constant(&paren.expr, earlier, depth),
            Expr::Tpl(template) => {
                let mut text = String::new();
                for (i, quasi) in template.quasis.iter().enumerate() {
                    text.push_str(&quasi.cooked.as_ref()?.to_string_lossy());
                    if let Some(part) = template.exprs.get(i) {
                        text.push_str(&self.enum_constant(part, earlier, depth)?.text());
                    }
                }
                Some(Constant::Text(text))
            }
            Expr::Unary(unary) => {
                let Constant::Number(n) = self.enum_constant(&unary.arg, earlier, depth)? else { return None };
                match unary.op {
                    UnaryOp::Minus => Some(Constant::Number(-n)),
                    UnaryOp::Plus => Some(Constant::Number(n)),
                    UnaryOp::Tilde => Some(Constant::Number(f64::from(!int32(n)))),
                    _ => None,
                }
            }
            Expr::Bin(binary) => {
                let left = self.enum_constant(&binary.left, earlier, depth)?;
                let right = self.enum_constant(&binary.right, earlier, depth)?;
                match (left, right) {
                    (Constant::Number(l), Constant::Number(r)) => arithmetic(binary.op, l, r).map(Constant::Number),
                    (l, r) if binary.op == BinaryOp::Add => Some(Constant::Text(l.text() + &r.text())),
                    _ => None,
                }
            }
            Expr::Ident(ident) => {
                if let Some(value) = earlier.value(&ident.sym) {
                    return value.clone();
                }
                self.named_constant(expr, &ident.sym, depth)
            }
            Expr::Member(member) => self.typed_constant(expr).or_else(|| self.member_constant(member, earlier)),
            _ => None,
        }
    }

    /// `E.A` before the types of the expressions are known: a member of the enum itself, or of one whose type is made.
    fn member_constant(&self, member: &MemberExpr, earlier: Earlier<'_>) -> Option<Constant> {
        let Expr::Ident(of) = &*member.obj else { return None };
        let name = match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::Computed(computed) => match &*computed.expr {
                Expr::Lit(Lit::Str(text)) => text.value.to_string_lossy().into_owned(),
                _ => return None,
            },
            MemberProp::PrivateName(_) => return None,
        };
        if *of.sym == *earlier.of {
            return earlier.value(&name).cloned().flatten();
        }
        let members = self.types.members(self.lookup_type(&of.sym)?);
        members.into_iter().find_map(|ty| match self.types.get(ty) {
            Type::EnumMember { name: found, value, .. } if *found == name => self.literal_constant(*value),
            _ => None,
        })
    }

    /// A name outside the enum: a member of another enum, or a `const` whose value is a constant expression.
    fn named_constant(&self, expr: &Expr, name: &str, depth: usize) -> Option<Constant> {
        if let Some(value) = self.typed_constant(expr) {
            return Some(value);
        }
        let hoisted = self.declared.pending_consts.get(name);
        let init = hoisted.or_else(|| {
            let symbol = self.lookup(name)?;
            let symbol = self.symbols[symbol].alias.unwrap_or(symbol);
            self.declared.const_values.get(&symbol)
        })?;
        (depth < CONSTANT_DEPTH).then(|| self.enum_constant(init, Earlier::NONE, depth + 1)).flatten()
    }

    /// The value the type of a read already holds: a literal, or a member of an enum with a literal value.
    fn typed_constant(&self, expr: &Expr) -> Option<Constant> {
        let ty = self.ir.type_of(self.file, expr)?;
        let ty = match self.types.get(ty) {
            Type::EnumMember { value, .. } => *value,
            _ => ty,
        };
        self.literal_constant(ty)
    }

    fn literal_constant(&self, ty: TypeId) -> Option<Constant> {
        match self.types.get(ty) {
            Type::NumberLiteral(bits) => Some(Constant::Number(f64::from_bits(*bits))),
            Type::StringLiteral(text) => Some(Constant::Text(text.clone())),
            _ => None,
        }
    }

    /// Records the value of `const name = init` when it may be a constant expression an enum member reads, before
    /// the module that declares it is checked: an enum of another module may read it first.
    pub(crate) fn record_const_value(&mut self, kind: SymbolKind, declarator: &VarDeclarator, index: usize) {
        let (Pat::Ident(binding), Some(init)) = (&declarator.name, declarator.init.as_deref()) else { return };
        let init = without_const(init);
        if kind == SymbolKind::Const && is_symbol_call(init) && binding.type_ann.as_deref().is_none_or(is_unique_symbol)
        {
            let key = self.unique_key(&binding.id);
            self.ir.record_unique_key(index, key);
        }
        if kind == SymbolKind::Const && binding.type_ann.is_none() {
            self.declared.widening_consts.insert(index);
            self.record_const_object(declarator, index);
        }
        if kind == SymbolKind::Const
            && let Some((_, init)) = constant_of(declarator)
        {
            self.declared.const_values.insert(index, init);
        }
    }

    /// The name as a key of the symbol that the `const` `name` of this file holds: `[name]`, or `[name#2]` when another
    /// `const` of the program with the same name has that one.
    fn unique_key(&mut self, name: &Ident) -> String {
        let keys = &mut self.declared.unique_keys;
        let place = (self.file, name.span.lo);
        if let Some(key) = keys.get(&place) {
            return key.clone();
        }
        let first = std::iter::once(format!("[{}]", name.sym));
        let others = (2..).map(|n: usize| format!("[{}#{n}]", name.sym));
        let mut free = first.chain(others).filter(|key| !keys.values().any(|taken| taken == key));
        let key = free.next().unwrap_or_default();
        keys.insert(place, key.clone());
        key
    }

    /// The name and the key name of `const name = value` when its value is a fixed key: a string or a number it is
    /// given with no annotation, or a `Symbol()` of its own (unannotated or `unique symbol`).
    pub(crate) fn key_of_const(&mut self, declarator: &VarDeclarator) -> Option<(String, String)> {
        let (Pat::Ident(binding), Some(init)) = (&declarator.name, declarator.init.as_deref()) else { return None };
        let name = binding.id.sym.to_string();
        let init = without_const(init);
        if is_symbol_call(init) && binding.type_ann.as_deref().is_none_or(is_unique_symbol) {
            return Some((name, self.unique_key(&binding.id)));
        }
        if binding.type_ann.is_some() {
            return None;
        }
        match init {
            Expr::Lit(Lit::Str(s)) => Some((name, s.value.to_string_lossy().into_owned())),
            Expr::Lit(Lit::Num(n)) => Some((name, number_text(n.value))),
            _ => None,
        }
    }

    /// A computed member's initializer of type `ty`: TS2474 in a `const enum`; TS18033 when it is not a number.
    pub(crate) fn check_computed_member(&mut self, init: &Expr, ty: TypeId, is_const: bool) {
        use rtc_swc::common::Spanned;
        if is_const {
            let message = "const enum member initializers must be constant expressions.".to_owned();
            self.report_official(2474, init.span(), message);
            return;
        }
        let fits = ty == well_known::ERROR
            || matches!(self.types.get(ty), Type::EnumMember { .. })
            || self.relations.assignable(&mut self.types, ty, well_known::NUMBER);
        if !fits {
            let widened = self.types.widen(ty);
            let shown = self.types.display(widened);
            let message = format!(
                "Type '{shown}' is not assignable to type 'number' as required for computed enum member values."
            );
            self.report_official(18033, init.span(), message);
        }
    }
}

/// The name and the initializer of `const name = init` when it may be a constant enum expression: one without a type.
pub(crate) fn constant_of(declarator: &VarDeclarator) -> Option<(String, Expr)> {
    let (Pat::Ident(binding), Some(init)) = (&declarator.name, declarator.init.as_deref()) else { return None };
    let init = without_const(init);
    let candidate =
        matches!(init, Expr::Lit(_) | Expr::Bin(_) | Expr::Unary(_) | Expr::Tpl(_) | Expr::Ident(_) | Expr::Member(_));
    (candidate && binding.type_ann.is_none()).then(|| (binding.id.sym.to_string(), init.clone()))
}

/// Whether `expr` is a call of `Symbol`, which makes a new symbol.
fn is_symbol_call(expr: &Expr) -> bool {
    matches!(expr, Expr::Call(call) if matches!(&call.callee, rtc_swc::ast::Callee::Expr(callee) if matches!(callee.as_ref(), Expr::Ident(name) if &*name.sym == "Symbol")))
}

/// Whether an annotation is `unique symbol`.
pub(crate) fn is_unique_symbol(annotation: &rtc_swc::ast::TsTypeAnn) -> bool {
    matches!(annotation.type_ann.as_ref(), rtc_swc::ast::TsType::TsTypeOperator(operator) if operator.op == rtc_swc::ast::TsTypeOperatorOp::Unique)
}

/// An initializer without its parentheses and its `as const`, which leave a literal the value it is.
fn without_const(expr: &Expr) -> &Expr {
    match crate::flow::unparenthesized(expr) {
        Expr::TsConstAssertion(assertion) => without_const(&assertion.expr),
        expr => expr,
    }
}

/// How many bits a shift moves over: a longer one starts again.
const SHIFT_WIDTH: f64 = 32.0;

impl Checker {
    /// TS6807 for a shift in an enum by 32 bits or more, which moves by the rest alone.
    pub(crate) fn check_long_shift(&mut self, init: &Expr) {
        let Expr::Bin(binary) = crate::flow::unparenthesized(init) else { return };
        if !matches!(binary.op, BinaryOp::LShift | BinaryOp::RShift | BinaryOp::ZeroFillRShift) {
            return;
        }
        let Some(Constant::Number(by)) = self.enum_constant(&binary.right, Earlier::NONE, 0) else { return };
        if by.abs() < SHIFT_WIDTH {
            return;
        }
        let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
        let span = rtc_swc::common::Spanned::span(&binary.left);
        let left = text.get(crate::binder::offset(span.lo) as usize..crate::binder::offset(span.hi) as usize);
        let message = format!(
            "This operation can be simplified. This shift is identical to `{} {} {}`.",
            left.unwrap_or_default(),
            binary.op.as_str(),
            number_text(by % SHIFT_WIDTH)
        );
        self.report_official(6807, binary.span, message);
    }
}
