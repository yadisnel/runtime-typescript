//! Computed keys: the names a key may be, by its literal type, and what to do for each when it runs.

use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::{Expr, Lit, MemberExpr, MemberProp, PropName};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Type as Checked, TypeId};

use crate::assign::written_name;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;

/// A key of a literal type.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Key {
    Text(String),
    Number(f64),
}

impl Key {
    /// The literal, as an error shows it.
    pub fn shown(&self) -> String {
        match self {
            Key::Text(text) => rtc_types::quoted(text),
            Key::Number(number) => rtc_types::number_text(*number),
        }
    }

    /// The name of the member it reads.
    pub fn name(&self) -> String {
        match self {
            Key::Text(text) => text.clone(),
            Key::Number(number) => rtc_types::number_text(*number),
        }
    }
}

/// The members an access may name.
#[derive(Clone, Debug)]
pub(crate) enum Named {
    One(String),
    /// The value of the key, which tells which one it is.
    OneOf(Value, Vec<Key>),
}

impl ModuleCx<'_> {
    /// The keys that the value of `expr` may be; none when its type is not of literals alone.
    pub fn keys(&self, expr: &Expr) -> Vec<Key> {
        if let Some(name) = self.shared.model.symbol_key(self.file, expr) {
            return vec![Key::Text(name)];
        }
        match bare(expr) {
            Expr::Lit(Lit::Str(text)) => {
                return text.value.as_str().map(|text| Key::Text(text.to_owned())).into_iter().collect();
            }
            Expr::Lit(Lit::Num(number)) => return vec![Key::Number(number.value)],
            _ => {}
        }
        let Some(ty) = self.program().type_of(self.file, expr) else { return Vec::new() };
        let members = self.type_members(self.concrete(ty)).into_iter().map(|member| self.key(member));
        members.collect::<Option<Vec<_>>>().unwrap_or_default()
    }

    /// Whether only the value of the key of `member` tells which member it is.
    pub fn is_position(&self, member: &MemberExpr) -> bool {
        matches!(&member.prop, MemberProp::Computed(computed) if self.keys(&computed.expr).is_empty())
    }

    fn key(&self, ty: TypeId) -> Option<Key> {
        match self.structure(ty) {
            Checked::StringLiteral(text) => Some(Key::Text(text)),
            Checked::NumberLiteral(bits) => Some(Key::Number(f64::from_bits(bits))),
            Checked::EnumMember { value, .. } => self.key(value),
            _ => None,
        }
    }
}

impl FunctionCx<'_, '_> {
    /// The members that the key of a pattern names, after its expression runs.
    pub fn names_of(&mut self, key: &PropName) -> Lower<Named> {
        let named = match key {
            PropName::Computed(computed) => self.named_by(&computed.expr)?,
            key => rtc_analysis::model::key_name(self.cx.shared.model, self.cx.file, key).map(Named::One),
        };
        named.map_or_else(|| self.fail(key.span(), "a key whose name is not known"), Ok)
    }

    /// The name of the key of an object literal, whose expression runs if it has one.
    pub fn key_of(&mut self, key: &PropName) -> Lower<String> {
        match self.names_of(key)? {
            Named::One(name) => Ok(name),
            Named::OneOf(..) => self.fail(key.span(), "a key of several names in an object literal"),
        }
    }

    /// The members that `prop` names, after its expression runs; none when only its value tells.
    pub fn named_member(&mut self, prop: &MemberProp) -> Lower<Option<Named>> {
        match (written_name(prop), prop) {
            (Some(name), _) => Ok(Some(Named::One(name))),
            (None, MemberProp::Computed(computed)) => self.named_by(&computed.expr),
            (None, _) => Ok(None),
        }
    }

    /// The members that `key` names.
    pub fn named_by(&mut self, key: &Expr) -> Lower<Option<Named>> {
        let mut keys = self.cx.keys(key);
        if keys.is_empty() {
            return Ok(None);
        }
        if keys.len() == 1 {
            let is_symbol = self.cx.shared.model.symbol_key(self.cx.file, key).is_some();
            if !matches!(bare(key), Expr::Lit(Lit::Str(_) | Lit::Num(_))) && !is_symbol {
                let value = self.expr(key)?;
                self.only_keys(value, &keys, key.span())?;
            }
            return Ok(Some(Named::One(keys.remove(0).name())));
        }
        let value = self.expr(key)?;
        self.only_keys(value, &keys, key.span())?;
        Ok(Some(Named::OneOf(value, keys)))
    }

    /// What `each` gives for the name of `member`, or for the one of its names that its key is.
    pub fn per_name(
        &mut self,
        member: &MemberExpr,
        mut each: impl FnMut(&mut Self, &str) -> Lower<Value>,
    ) -> Lower<Value> {
        match self.named_member(&member.prop)? {
            Some(Named::One(name)) => each(self, &name),
            Some(Named::OneOf(key, keys)) => {
                self.choose((key, &keys), member.span, |f, position| each(f, &keys[position].name()))
            }
            None => self.fail(member.span, "a member whose name is not known"),
        }
    }

    /// What `each` gives for the position in `keys` of the one that `value` is, as a value of any of the types it gives.
    pub fn choose(
        &mut self,
        (value, keys): (Value, &[Key]),
        span: Span,
        mut each: impl FnMut(&mut Self, usize) -> Lower<Value>,
    ) -> Lower<Value> {
        let mut ways = Vec::new();
        for (position, key) in keys.iter().enumerate() {
            let (chosen, next) = (self.body.block(), self.body.block());
            if position + 1 < keys.len() {
                let equal = self.is_key(value, key, span)?;
                self.body.branch(equal, chosen, next);
            } else {
                self.body.jump(chosen);
            }
            self.body.go_to(chosen);
            let made = each(self, position)?;
            let done = self.body.block();
            self.body.jump(done);
            ways.push((done, made));
            self.body.go_to(next);
        }
        self.body.end(rtc_ir::Op::Unreachable);
        self.join_ways(ways, span)
    }

    /// The value of the path that runs, each with the block it ends in, as a value of any of their types.
    pub fn join_ways(&mut self, ways: Vec<(BlockId, Value)>, span: Span) -> Lower<Value> {
        let types: Vec<Type> = ways.iter().map(|(_, made)| self.ty(*made)).collect();
        let ty = self.cx.union(&types);
        let (join, out) = self.join(ty.clone());
        for (done, made) in ways {
            self.body.go_to(done);
            let made = self.convert(made, &ty, span)?;
            self.body.jump_with(join, made);
        }
        self.body.go_to(join);
        Ok(out)
    }

    pub fn is_key(&mut self, value: Value, key: &Key, span: Span) -> Lower<Value> {
        let key = match key {
            Key::Number(number) => self.number(*number),
            Key::Text(text) => self.string(text),
        };
        self.strict_equal(value, key, span)
    }
}
