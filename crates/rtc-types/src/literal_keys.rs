//! The keys an object literal writes more than once. The official compiler looks at them twice: the declarations of one
//! symbol that exclude each other, as a method and anything else or two getters, are TS2300 at each of them; and a value
//! written again is TS1117, a second getter or setter TS1118, and two members of different kinds TS1119. The last two end
//! the search in their literal.

use std::collections::BTreeMap;

use rtc_swc::ast::{Expr, Lit, Prop, PropName, UnaryOp};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::Type;

/// What a literal writes under a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    Value,
    Method,
    Getter,
    Setter,
    /// Both functions of an accessor.
    Accessor,
}

impl Written {
    fn is_accessor(self) -> bool {
        matches!(self, Self::Getter | Self::Setter | Self::Accessor)
    }
}

/// The keys a literal has written so far.
#[derive(Debug, Default)]
pub(crate) struct WrittenKeys {
    kinds: BTreeMap<String, Written>,
    /// The declarations that make the symbol of each name.
    declared: BTreeMap<String, Vec<(Written, Span)>>,
    /// Where TS2300 was reported.
    reported: Vec<Span>,
    /// Whether a TS1118 or a TS1119 ended the search.
    ended: bool,
    /// The values and the methods written, each by its name with the place of its key.
    pub(crate) values: BTreeMap<String, Span>,
}

impl WrittenKeys {
    /// Adds a declaration of the symbol `name`; where to report TS2300.
    fn declare(&mut self, name: String, kind: Written, span: Span) -> Vec<Span> {
        let others = self.declared.entry(name).or_default();
        let is_method = |other| other == Written::Method || kind == Written::Method;
        let excludes = |other: Written| is_method(other) || (other == kind && kind != Written::Value);
        if !others.iter().any(|(other, _)| excludes(*other)) {
            others.push((kind, span));
            return Vec::new();
        }
        let places: Vec<Span> = others.iter().map(|(_, at)| *at).chain([span]).collect();
        let new: Vec<Span> = places.into_iter().filter(|at| !self.reported.contains(at)).collect();
        self.reported.extend(&new);
        new
    }

    /// Adds what is written under `name`; the number of its error, if it has one.
    fn write(&mut self, name: String, kind: Written) -> Option<u32> {
        if self.ended {
            return None;
        }
        let Some(before) = self.kinds.get_mut(&name) else {
            self.kinds.insert(name, kind);
            return None;
        };
        let number = match (*before, kind) {
            (Written::Getter, Written::Setter) | (Written::Setter, Written::Getter) => {
                *before = Written::Accessor;
                return None;
            }
            (one, other) if one.is_accessor() && other.is_accessor() => 1118,
            (Written::Value, Written::Value) => 1117,
            // TS2300 already.
            (Written::Method, Written::Method) => return None,
            _ => 1119,
        };
        self.ended = number != 1117;
        Some(number)
    }
}

impl Checker {
    /// Reports the key of `prop` when `keys`, those before it in its literal, have it.
    pub(crate) fn duplicate_key(&mut self, prop: &Prop, keys: &mut WrittenKeys) {
        self.check_literal_name(prop);
        let (key, kind) = match prop {
            Prop::KeyValue(kv) => (&kv.key, Written::Value),
            Prop::Method(m) => (&m.key, Written::Method),
            Prop::Getter(g) => (&g.key, Written::Getter),
            Prop::Setter(s) => (&s.key, Written::Setter),
            Prop::Shorthand(ident) => {
                let name = ident.sym.to_string();
                return self.report_key(keys, (Some(name.clone()), Some(name)), (Written::Value, ident.span));
            }
            Prop::Assign(_) => return,
        };
        self.report_key(keys, (literal_key(key), self.written_key(key)), (kind, key.span()));
    }

    /// Adds to `keys` a key at `at`, by the name it is written with and the one it has once constants are read.
    fn report_key(
        &mut self,
        keys: &mut WrittenKeys,
        (literal, name): (Option<String>, Option<String>),
        (kind, at): (Written, Span),
    ) {
        if let Some(literal) = literal {
            let message = format!("Duplicate identifier '{literal}'.");
            for at in keys.declare(literal, kind, at) {
                self.report_numbered(codes::DUPLICATE, 2300, at, message.clone());
            }
        }
        if let (Some(name), Written::Value | Written::Method) = (&name, kind) {
            keys.values.insert(name.clone(), at);
        }
        let Some(number) = name.and_then(|name| keys.write(name, kind)) else { return };
        let message = match number {
            1118 => "An object literal cannot have multiple get/set accessors with the same name.",
            1119 => "An object literal cannot have property and accessor with the same name.",
            _ => "An object literal cannot have multiple properties with the same name.",
        };
        self.report_numbered(codes::DUPLICATE, number, at, message.to_owned());
    }

    /// The name a key gives its property, through the constant a computed one reads: a literal, a member of an enum or
    /// a symbol of its own.
    fn written_key(&self, key: &PropName) -> Option<String> {
        let PropName::Computed(computed) = key else { return prop_name(key) };
        if let Some(name) = literal_key(key).or_else(|| self.symbol_key_name(&computed.expr)) {
            return Some(name);
        }
        let ty = self.ir.type_of(self.file, &computed.expr)?;
        let value = match self.types.get(ty) {
            Type::EnumMember { value, .. } => *value,
            _ => ty,
        };
        match self.types.get(value) {
            Type::StringLiteral(text) => Some(text.clone()),
            Type::NumberLiteral(bits) => Some(crate::number_text(f64::from_bits(*bits))),
            _ => None,
        }
    }
}

/// Whether a computed key is written as a literal, with its sign if it is a number.
pub(crate) fn is_literal_expr(key: &Expr) -> bool {
    match key {
        Expr::Lit(Lit::Str(_) | Lit::Num(_)) => true,
        Expr::Tpl(text) => text.exprs.is_empty(),
        Expr::Unary(unary) => {
            matches!(unary.op, UnaryOp::Plus | UnaryOp::Minus) && matches!(unary.arg.as_ref(), Expr::Lit(Lit::Num(_)))
        }
        _ => false,
    }
}

/// The name a key gives its property, a computed key of a literal included: `[1]` and `[+1]` name `1`, `[-1]` names
/// `-1`, `["a"]` names `a`, as the official compiler reads them for duplicates.
pub(crate) fn literal_key(key: &PropName) -> Option<String> {
    let PropName::Computed(computed) = key else { return prop_name(key) };
    match computed.expr.as_ref() {
        Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        Expr::Lit(Lit::Num(n)) => Some(crate::number_text(n.value)),
        Expr::Tpl(text) if text.exprs.is_empty() => {
            text.quasis.first()?.cooked.as_ref().map(|t| t.to_string_lossy().into_owned())
        }
        Expr::Unary(unary) => match (unary.op, unary.arg.as_ref()) {
            (UnaryOp::Plus, Expr::Lit(Lit::Num(n))) => Some(crate::number_text(n.value)),
            (UnaryOp::Minus, Expr::Lit(Lit::Num(n))) => Some(crate::number_text(-n.value)),
            _ => None,
        },
        _ => prop_name(key),
    }
}
