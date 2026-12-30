//! The order of the properties of an object literal (008 FR-001). Two object types that differ only in the order of their
//! properties are one type, whose order is that of the first declaration, so the order of a literal is the one it
//! writes its keys in, not the one of its type.

use rtc_swc::ast::{Expr, ObjectLit, Prop, PropName, PropOrSpread, SpreadElement};
use rtc_types::intern::{Interner, Property, well_known};

use crate::model::{Model, Node, key_name, peel};
use crate::shapes::literal_type_properties;
use crate::subst::{Env, apply, open};

/// `properties`, those of the type of the literal `object` of `file`, with the ones it writes in the order it writes
/// them. The others, which are optional, keep their places.
pub(crate) fn in_written_order(
    model: &Model<'_>,
    types: &mut Interner,
    (file, object): (usize, &ObjectLit),
    env: &Env,
    properties: &[Property],
) -> Vec<Property> {
    let mut keys = Keys { model, env, open: Vec::new() };
    let written = keys.of_literal(types, file, object);
    let mut ordered = written.iter().filter_map(|name| properties.iter().find(|p| p.name == *name).cloned());
    let placed = properties.iter().map(|property| {
        let next = if written.contains(&property.name) { ordered.next() } else { None };
        next.unwrap_or_else(|| property.clone())
    });
    placed.collect()
}

/// What looks for the keys of a literal.
struct Keys<'a, 'p> {
    model: &'a Model<'p>,
    env: &'a Env,
    /// The literals whose keys are being looked for: one may spread itself through others, in a program that fails when it
    /// runs.
    open: Vec<Node>,
}

impl Keys<'_, '_> {
    /// The keys of `object` in the order they enter the object it makes, each once.
    fn of_literal(&mut self, types: &mut Interner, file: usize, object: &ObjectLit) -> Vec<String> {
        let node = Node::new(file, object.span);
        if self.open.contains(&node) {
            return Vec::new();
        }
        self.open.push(node);
        let mut keys: Vec<String> = Vec::new();
        for prop in &object.props {
            let entering = match prop {
                PropOrSpread::Spread(spread) => self.of_spread(types, file, spread),
                PropOrSpread::Prop(prop) => self.of_prop(file, prop).into_iter().collect(),
            };
            for key in entering {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        self.open.pop();
        keys
    }

    fn of_prop(&self, file: usize, prop: &Prop) -> Option<String> {
        let named = |key: &PropName| key_name(self.model, file, key);
        match prop {
            Prop::Shorthand(name) => Some(name.sym.to_string()),
            Prop::Assign(assign) => Some(assign.key.sym.to_string()),
            Prop::KeyValue(kv) => named(&kv.key),
            Prop::Method(method) => named(&method.key),
            Prop::Getter(getter) => named(&getter.key),
            Prop::Setter(setter) => named(&setter.key),
        }
    }

    /// The keys that a spread copies: those of the literal, when the value is that of a constant declared with one, and
    /// otherwise those of its type.
    fn of_spread(&mut self, types: &mut Interner, file: usize, spread: &SpreadElement) -> Vec<String> {
        let model = self.model;
        if let Expr::Ident(name) = peel(&spread.expr)
            && let Some((file, literal, object)) = model.symbol(file, name).and_then(|s| model.literal_object(s))
        {
            let properties = literal_type_properties(model, types, (file, literal, object), self.env);
            let written = self.of_literal(types, file, object);
            let unwritten = properties.into_iter().map(|p| p.name).filter(|name| !written.contains(name));
            return written.iter().cloned().chain(unwritten).collect();
        }
        let ty = model.program.type_of(file, &spread.expr).unwrap_or(well_known::ERROR);
        let ty = apply(types, ty, self.env);
        let members: Vec<_> = types.members(ty).into_iter().map(|member| open(types, member)).collect();
        members.into_iter().flat_map(|member| types.declared_properties(member)).map(|p| p.name).collect()
    }
}
