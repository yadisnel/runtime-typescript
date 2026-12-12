//! Control-flow narrowing (007 T007, FR-003): a condition narrows the names it tests in the code it guards, as the
//! official compiler narrows them: truthiness, `!`, `&&`, `||`, `typeof x === "…"`, and equality with `undefined`,
//! `null` or a literal. An assignment narrows a name to the type assigned.

use std::collections::HashMap;

use rtc_swc::ast::{BinaryOp, Expr, Lit, UnaryOp};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

/// What a condition tells about one name: its symbol and its type where the condition has the value it was asked for.
pub(crate) type Fact = (usize, TypeId);

impl Checker {
    /// Opens a frame of narrowed types holding `facts`.
    pub fn push_facts(&mut self, facts: Vec<Fact>) {
        self.narrowing.push(facts.into_iter().collect());
    }

    /// Closes the innermost frame of narrowed types.
    pub fn pop_facts(&mut self) {
        self.narrowing.pop();
    }

    /// Narrows `symbol` to `ty` in the innermost frame.
    pub fn narrow_to(&mut self, symbol: usize, ty: TypeId) {
        if let Some(frame) = self.narrowing.last_mut() {
            frame.insert(symbol, ty);
        }
    }

    /// The type `symbol` is narrowed to at this point, innermost frame first.
    pub fn narrowed(&self, symbol: usize) -> Option<TypeId> {
        self.narrowing.iter().rev().find_map(|frame: &HashMap<usize, TypeId>| frame.get(&symbol).copied())
    }

    /// What `test` tells when it is `truthy` (or falsy).
    pub fn facts(&mut self, test: &Expr, truthy: bool) -> Vec<Fact> {
        match test {
            Expr::Paren(paren) => self.facts(&paren.expr, truthy),
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => self.facts(&unary.arg, !truthy),
            Expr::Bin(binary) => match binary.op {
                BinaryOp::LogicalAnd if truthy => self.both(&binary.left, &binary.right, true),
                BinaryOp::LogicalOr if !truthy => self.both(&binary.left, &binary.right, false),
                BinaryOp::EqEqEq | BinaryOp::EqEq => self.equality(&binary.left, &binary.right, truthy, binary.op),
                BinaryOp::NotEqEq | BinaryOp::NotEq => self.equality(&binary.left, &binary.right, !truthy, binary.op),
                _ => Vec::new(),
            },
            Expr::Ident(_) => {
                let Some((symbol, ty)) = self.reference(test) else { return Vec::new() };
                let kept = self.filter(ty, |types, member| truthiness(types.get(member)) != Some(!truthy));
                vec![(symbol, kept)]
            }
            _ => Vec::new(),
        }
    }

    fn both(&mut self, left: &Expr, right: &Expr, truthy: bool) -> Vec<Fact> {
        let mut facts = self.facts(left, truthy);
        self.push_facts(facts.clone());
        facts.extend(self.facts(right, truthy));
        self.pop_facts();
        facts
    }

    /// `left == right` when `equal`, `left != right` otherwise, `loose` for `==` and `!=`.
    fn equality(&mut self, left: &Expr, right: &Expr, equal: bool, op: BinaryOp) -> Vec<Fact> {
        let loose = matches!(op, BinaryOp::EqEq | BinaryOp::NotEq);
        if let Some(fact) = self.typeof_test(left, right, equal).or_else(|| self.typeof_test(right, left, equal)) {
            return vec![fact];
        }
        let (name, other) = match (self.reference(left), self.reference(right)) {
            (Some(name), _) if !is_undefined(left) => (name, right),
            (_, Some(name)) if !is_undefined(right) => (name, left),
            _ => return Vec::new(),
        };
        let (symbol, ty) = name;
        let matched: Option<TypeId> = if is_undefined(other) {
            Some(well_known::UNDEFINED)
        } else if let Expr::Lit(Lit::Null(_)) = other {
            Some(well_known::NULL)
        } else if let Expr::Lit(lit) = other {
            Some(self.literal_type(lit))
        } else {
            None
        };
        let Some(value) = matched else { return Vec::new() };
        let nullish = value == well_known::NULL || value == well_known::UNDEFINED;
        let kept = if equal {
            if loose && nullish {
                self.filter(ty, |_, m| m == well_known::NULL || m == well_known::UNDEFINED)
            } else if self.types.members(ty).contains(&value) || nullish || self.assignable(value, ty) {
                value
            } else {
                ty
            }
        } else if nullish {
            self.filter(ty, |_, m| m != value && !(loose && (m == well_known::NULL || m == well_known::UNDEFINED)))
        } else {
            self.filter(ty, |_, m| m != value)
        };
        vec![(symbol, kept)]
    }

    /// `typeof name === "tag"`.
    fn typeof_test(&mut self, operand: &Expr, tag: &Expr, equal: bool) -> Option<Fact> {
        let Expr::Unary(unary) = operand else { return None };
        if unary.op != UnaryOp::TypeOf {
            return None;
        }
        let Expr::Lit(Lit::Str(tag)) = tag else { return None };
        let tag = tag.value.to_string_lossy().into_owned();
        let (symbol, ty) = self.reference(&unary.arg)?;
        let kept = self.filter(ty, |types, member| (typeof_tag(types.get(member)) == tag) == equal);
        Some((symbol, kept))
    }

    /// The symbol a name refers to and its type at this point.
    fn reference(&self, expr: &Expr) -> Option<(usize, TypeId)> {
        let Expr::Ident(ident) = expr else { return None };
        let symbol = self.lookup(&ident.sym)?;
        Some((symbol, self.narrowed(symbol).unwrap_or(self.symbols[symbol].ty)))
    }

    /// The members of `ty` that `keep` keeps, `boolean` split into `true` and `false`.
    fn filter(&mut self, ty: TypeId, keep: impl Fn(&crate::intern::Interner, TypeId) -> bool) -> TypeId {
        if ty == well_known::ERROR {
            return ty;
        }
        let mut members = Vec::new();
        for member in self.types.members(ty) {
            if member == well_known::BOOLEAN {
                members.extend([well_known::TRUE, well_known::FALSE]);
            } else {
                members.push(member);
            }
        }
        let kept: Vec<TypeId> = members.into_iter().filter(|m| keep(&self.types, *m)).collect();
        self.types.union(&kept)
    }

    /// The type of a literal.
    pub fn literal_type(&mut self, lit: &Lit) -> TypeId {
        match lit {
            Lit::Num(n) => self.types.intern(Type::NumberLiteral(n.value.to_bits())),
            Lit::Str(s) => self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned())),
            Lit::Bool(b) => self.types.intern(Type::BooleanLiteral(b.value)),
            Lit::Null(_) => well_known::NULL,
            Lit::BigInt(_) => well_known::BIGINT,
            _ => well_known::ERROR,
        }
    }
}

fn is_undefined(expr: &Expr) -> bool {
    matches!(expr, Expr::Ident(ident) if &*ident.sym == "undefined")
}

/// Whether every value of `ty` is truthy (`Some(true)`), falsy (`Some(false)`), or either (`None`).
fn truthiness(ty: &Type) -> Option<bool> {
    match ty {
        Type::Undefined | Type::Null | Type::Void => Some(false),
        Type::BooleanLiteral(value) => Some(*value),
        Type::NumberLiteral(bits) => Some(f64::from_bits(*bits) != 0.0 && !f64::from_bits(*bits).is_nan()),
        Type::StringLiteral(text) => Some(!text.is_empty()),
        Type::Object { .. } | Type::Array { .. } | Type::Tuple { .. } => Some(true),
        _ => None,
    }
}

/// The result of `typeof` for a value of `ty`.
fn typeof_tag(ty: &Type) -> &'static str {
    match ty {
        Type::String | Type::StringLiteral(_) => "string",
        Type::Number | Type::NumberLiteral(_) => "number",
        Type::Boolean | Type::BooleanLiteral(_) => "boolean",
        Type::BigInt => "bigint",
        Type::Undefined | Type::Void => "undefined",
        Type::Object { calls, .. } if !calls.is_empty() => "function",
        _ => "object",
    }
}
