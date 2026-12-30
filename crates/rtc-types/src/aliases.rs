//! Aliased conditions: a `const` without a type whose value is a condition or a property read
//! narrows as that expression would, where it is tested, as long as the names it reads are not assigned again: a
//! `const`, or a parameter its function never assigns. An alias of an alias counts up to five levels deep, as in the
//! official compiler.

use rtc_swc::ast::{Expr, IdentName, MemberExpr, MemberProp, ObjectPatProp, Pat, PropName, VarDeclKind, VarDeclarator};

use crate::binder::{Checker, SymbolKind};
use crate::flow::Fact;
use crate::intern::{Type, TypeId, well_known};

/// The deepest chain of aliases a condition follows.
const ALIAS_DEPTH: usize = 5;

/// Whether an initializer can stand for a condition or a discriminant where its `const` is tested.
fn aliasable(init: &Expr) -> bool {
    match init {
        Expr::Paren(paren) => aliasable(&paren.expr),
        Expr::Bin(_) | Expr::Unary(_) | Expr::Member(_) | Expr::Call(_) => true,
        _ => false,
    }
}

/// Whether an expression is a reference a condition can narrow: a name, `this` or a chain of property reads.
fn is_reference(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_) | Expr::This(_) => true,
        Expr::Paren(paren) => is_reference(&paren.expr),
        Expr::Member(member) => matches!(member.prop, MemberProp::Ident(_)) && is_reference(&member.obj),
        _ => false,
    }
}

/// The names an expression reads at the root of its references, and whether it reads `this`.
fn roots<'a>(expr: &'a Expr, out: &mut Vec<&'a str>) {
    match expr {
        Expr::Ident(ident) => out.push(&ident.sym),
        Expr::Paren(paren) => roots(&paren.expr, out),
        Expr::Unary(unary) => roots(&unary.arg, out),
        Expr::Bin(binary) => {
            roots(&binary.left, out);
            roots(&binary.right, out);
        }
        Expr::Member(member) => {
            roots(&member.obj, out);
            if let MemberProp::Computed(computed) = &member.prop {
                roots(&computed.expr, out);
            }
        }
        Expr::Call(call) => call.args.iter().for_each(|arg| roots(&arg.expr, out)),
        _ => {}
    }
}

impl Checker {
    /// Records `const name = init` as an alias when its value can stand for a condition.
    /// A `const` with a type of its own holds a `boolean` or the like, not the condition.
    pub(crate) fn record_alias(&mut self, kind: VarDeclKind, declarator: &VarDeclarator, index: usize) {
        let Some(init) = declarator.init.as_deref() else { return };
        let annotated = matches!(&declarator.name, Pat::Ident(binding) if binding.type_ann.is_some());
        if kind == VarDeclKind::Const && !annotated && aliasable(init) {
            self.declared.aliases.insert(index, crate::flow::unparenthesized(init).clone());
        }
    }

    /// `const { kind, value: v } = obj`: each name stands for the property it reads (`obj.kind`), as a discriminant
    /// of `obj` where it is tested.
    pub(crate) fn record_destructured_aliases(&mut self, kind: VarDeclKind, declarator: &VarDeclarator) {
        let (Pat::Object(pattern), Some(init)) = (&declarator.name, declarator.init.as_deref()) else { return };
        if kind != VarDeclKind::Const || pattern.type_ann.is_some() || !is_reference(init) {
            return;
        }
        for prop in &pattern.props {
            let (key, local) = match prop {
                ObjectPatProp::KeyValue(pair) => match (&pair.key, pair.value.as_ref()) {
                    (PropName::Ident(key), Pat::Ident(local)) => (key.clone(), &local.id),
                    _ => continue,
                },
                ObjectPatProp::Assign(assign) if assign.value.is_none() => {
                    (IdentName { span: assign.key.id.span, sym: assign.key.id.sym.clone() }, &assign.key.id)
                }
                _ => continue,
            };
            let Some(index) = self.lookup(&local.sym) else { continue };
            let object = Box::new(crate::flow::unparenthesized(init).clone());
            let read = MemberExpr { span: key.span, obj: object, prop: MemberProp::Ident(key) };
            self.declared.aliases.insert(index, Expr::Member(read));
        }
    }

    /// What the test of a `const` that holds a condition (`const isFoo = obj.kind === "foo"`) tells. When a name of the
    /// condition may hold something else by now, or a property that it reads, what it tells of the names that do not
    /// change still holds.
    pub(crate) fn condition_facts(&mut self, test: &Expr, truthy: bool) -> Vec<Fact> {
        let Some((init, names)) = self.alias_init(test) else { return Vec::new() };
        let holds_all = names.iter().all(|name| self.is_steady(name)) && self.readonly_reads(&init);
        let mut facts = self.alias_facts(&init, truthy);
        if !holds_all {
            let steady = names.iter().filter(|name| self.is_steady(name));
            let steady: Vec<usize> = steady.filter_map(|name| self.lookup(name)).collect();
            facts.retain(|(symbol, _)| steady.contains(symbol));
        }
        facts
    }

    /// The expression that a `const` stands for, and the names it reads.
    fn alias_init(&mut self, expr: &Expr) -> Option<(Expr, Vec<String>)> {
        let Expr::Ident(ident) = crate::flow::unparenthesized(expr) else { return None };
        if self.declared.alias_depth >= ALIAS_DEPTH {
            return None;
        }
        let symbol = self.lookup(&ident.sym)?;
        let init = self.declared.aliases.get(&symbol)?.clone();
        let mut names = Vec::new();
        roots(&init, &mut names);
        let names = names.into_iter().map(str::to_owned).collect();
        Some((init, names))
    }

    /// Whether the variable `name` still holds what it held. One the program does not declare (`undefined`) is not
    /// assigned by it either.
    pub(crate) fn is_steady(&self, name: &str) -> bool {
        self.lookup(name).map(|index| self.declared_symbol(index)).is_none_or(|root| match self.symbols[root].kind {
            SymbolKind::Const | SymbolKind::Function | SymbolKind::Class | SymbolKind::Enum => true,
            SymbolKind::Parameter | SymbolKind::Let => self.last_assigned(root).is_none(),
            SymbolKind::TypeImport | SymbolKind::TypeExport => false,
        })
    }

    /// The discriminant that a tested `const` stands for (`const kind = obj.kind`), when the names it reads still hold
    /// what they held. The test compares the property itself, which need not.
    pub(crate) fn alias_of(&mut self, expr: &Expr) -> Option<Expr> {
        let (init, names) = self.alias_init(expr)?;
        names.iter().all(|name| self.is_steady(name)).then_some(init)
    }

    /// Whether the property reads of an alias's value hold still: each property on the way to what is narrowed is
    /// `readonly`; the last one of a read of a union, its discriminant, need not be.
    fn readonly_reads(&mut self, init: &Expr) -> bool {
        match init {
            Expr::Paren(paren) => self.readonly_reads(&paren.expr),
            Expr::Unary(unary) => self.readonly_reads(&unary.arg),
            Expr::Bin(binary) => self.readonly_reads(&binary.left) && self.readonly_reads(&binary.right),
            Expr::Call(call) => call.args.iter().all(|arg| self.readonly_reads(&arg.expr)),
            Expr::Member(member) => self.readonly_chain(member, true),
            _ => true,
        }
    }

    /// A chain of reads `a.b.c`: `c` must be `readonly` unless `last` may be a discriminant, and so must every
    /// property before it.
    fn readonly_chain(&mut self, member: &MemberExpr, last: bool) -> bool {
        let Some(object) = self.ir.type_of(self.file, &member.obj) else { return false };
        let discriminant = last && matches!(self.types.get(object), Type::Union(_));
        let held = discriminant
            || match &member.prop {
                MemberProp::Ident(name) => self.readonly_property(object, &name.sym),
                // An element of a `readonly` tuple or array.
                MemberProp::Computed(_) => {
                    matches!(
                        self.types.get(object),
                        Type::Tuple { readonly: true, .. } | Type::Array { readonly: true, .. }
                    )
                }
                MemberProp::PrivateName(_) => false,
            };
        let before = match member.obj.as_ref() {
            Expr::Member(inner) => self.readonly_chain(inner, false),
            Expr::Paren(paren) => match paren.expr.as_ref() {
                Expr::Member(inner) => self.readonly_chain(inner, false),
                _ => true,
            },
            _ => true,
        };
        held && before
    }

    /// Whether property `name` of a value of type `object` is `readonly` in every member of it.
    fn readonly_property(&mut self, object: TypeId, name: &str) -> bool {
        let object = self.receiver(object);
        let members = match self.types.get(object) {
            Type::Union(members) => members.clone(),
            _ => vec![object],
        };
        members.iter().all(|member| match self.types.get(*member) {
            Type::Object { properties, .. } => properties.iter().any(|p| p.name == name && p.readonly),
            Type::Class(_) => true,
            _ => false,
        })
    }

    /// What testing an alias tells: what its expression tells, one level deeper.
    pub(crate) fn alias_facts(&mut self, init: &Expr, truthy: bool) -> Vec<Fact> {
        self.declared.alias_depth += 1;
        let facts = self.facts(init, truthy);
        self.declared.alias_depth -= 1;
        facts
    }
}

/// The names an object pattern binds to properties of the value it destructures, with those properties: shorthand
/// names without a default and `key: name` pairs.
fn pattern_bindings(pattern: &rtc_swc::ast::ObjectPat) -> Vec<(String, Part)> {
    let part = |local: &rtc_swc::ast::Ident, key: &str| (local.sym.to_string(), Part::Property(key.to_owned()));
    pattern
        .props
        .iter()
        .filter_map(|prop| match prop {
            ObjectPatProp::KeyValue(pair) => match (&pair.key, pair.value.as_ref()) {
                (PropName::Ident(key), Pat::Ident(local)) => Some(part(&local.id, &key.sym)),
                _ => None,
            },
            ObjectPatProp::Assign(assign) if assign.value.is_none() => Some(part(&assign.key.id, &assign.key.id.sym)),
            _ => None,
        })
        .collect()
}

/// Names destructured from one value of a union type: testing one narrows the union, and the others with it.
#[derive(Clone, Debug)]
pub(crate) struct DestructuredGroup {
    /// The union the names were destructured from.
    union: TypeId,
    /// Each name's symbol, with the part it holds.
    members: Vec<(usize, Part)>,
}

/// What a name destructured from a value holds of it.
#[derive(Clone, Debug)]
enum Part {
    /// The property of this name.
    Property(String),
    /// The element at this position of a list.
    Element(usize),
}

/// The names an array pattern binds to elements of the list it destructures, with their positions. A name with a default
/// and the one of the rest are not among them, as in the official compiler.
fn element_bindings(pattern: &rtc_swc::ast::ArrayPat) -> Vec<(String, Part)> {
    let elements = pattern.elems.iter().enumerate();
    elements
        .filter_map(|(at, element)| match element {
            Some(Pat::Ident(local)) => Some((local.id.sym.to_string(), Part::Element(at))),
            _ => None,
        })
        .collect()
}

impl Checker {
    /// Records the names a pattern destructures from a value of a union type; a group one of whose names is assigned
    /// again tells nothing.
    pub(crate) fn record_destructured_group(&mut self, pattern: &Pat, ty: TypeId) {
        let bindings = match pattern {
            Pat::Object(object) => pattern_bindings(object),
            Pat::Array(array) => element_bindings(array),
            Pat::Rest(rest) => return self.record_destructured_group(&rest.arg, ty),
            _ => return,
        };
        let union = self.types.expand(ty);
        if !matches!(self.types.get(union), Type::Union(_)) {
            return;
        }
        let mut members = Vec::new();
        for (local, key) in bindings {
            let Some(symbol) = self.lookup_local(&local) else { return };
            members.push((symbol, key));
        }
        if members.len() > 1 {
            self.declared.groups.push(DestructuredGroup { union, members });
        }
    }

    /// The type of `part` of a value of type `ty`.
    fn part_of(&mut self, ty: TypeId, part: &Part) -> Option<TypeId> {
        match part {
            Part::Property(name) => self.property(ty, name),
            Part::Element(at) => Some(self.element_at(ty, *at)),
        }
    }

    /// The members of the union of `group` whose part named by `symbol` may hold a `narrowed`; none for `never`.
    fn union_members_with(&mut self, group: &DestructuredGroup, symbol: usize, narrowed: TypeId) -> Vec<TypeId> {
        let part = group.members.iter().find(|(named, _)| *named == symbol).map(|(_, part)| part);
        let Some(part) = part.filter(|_| narrowed != well_known::NEVER) else { return Vec::new() };
        let values = self.types.members(narrowed);
        let mut kept = self.types.members(group.union);
        kept.retain(|member| {
            self.part_of(*member, part).is_none_or(|held| values.iter().any(|value| self.assignable(*value, held)))
        });
        kept
    }

    /// The members of each of two types that fit the other one.
    fn in_both_types(&mut self, first: TypeId, second: TypeId) -> TypeId {
        let mut held = self.types.members(first);
        held.retain(|member| self.assignable(*member, second));
        let mut others = self.types.members(second);
        others.retain(|member| self.assignable(*member, first));
        held.extend(others);
        self.types.union(&held)
    }

    /// The facts a condition tells, with what a fact about one destructured name tells about the others: the
    /// members of the union whose property may hold the narrowed type, and each other name's property in them.
    pub(crate) fn with_destructured(&mut self, facts: Vec<Fact>) -> Vec<Fact> {
        let mut out = facts.clone();
        for (symbol, narrowed) in facts {
            let groups: Vec<DestructuredGroup> = self
                .declared
                .groups
                .iter()
                .filter(|g| g.members.iter().any(|(s, _)| *s == symbol))
                .filter(|g| g.members.iter().all(|(s, _)| self.last_assigned(*s).is_none()))
                .cloned()
                .collect();
            for group in groups {
                let kept = self.union_members_with(&group, symbol, narrowed);
                for (other, part) in group.members.iter().filter(|(s, _)| *s != symbol) {
                    let held: Vec<TypeId> = kept.iter().filter_map(|member| self.part_of(*member, part)).collect();
                    let told = self.types.union(&held);
                    let known = out.iter().rev().find(|(named, _)| named == other).map(|(_, ty)| *ty);
                    let known = known.unwrap_or_else(|| self.type_here(*other));
                    out.push((*other, self.in_both_types(known, told)));
                }
            }
        }
        out
    }
}
