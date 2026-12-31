//! Intersections: `A & B` is the type whose members put together when that gives one type, and a type of
//! its own when a part is not known yet (`T & object`) or is a primitive with members (`string & { tag: 1 }`).

use crate::binder::Checker;
use crate::intern::{Access, Interner, Property, Type, TypeId, well_known};

/// How many types an intersection of unions may give before it reads as the error type.
const LARGEST_PRODUCT: usize = 10_000;

/// How many references to unions one member of an intersection opens. A generic that names itself with other arguments
/// gives a new reference each time it is opened.
const MOST_OPENED: usize = 64;

/// What two members of an intersection give together.
enum Meeting {
    /// One type stands for both.
    One(TypeId),
    /// No value is of both.
    Nothing,
    /// Both stay.
    Both,
}

impl Interner {
    /// The type of a value that is of every type of `members`.
    pub fn intersect(&mut self, members: &[TypeId]) -> TypeId {
        let mut flat = Vec::new();
        for member in members {
            match self.get(*member) {
                Type::Intersection(inner) => flat.extend(inner.iter().copied()),
                Type::Unknown => {}
                _ => flat.push(*member),
            }
        }
        if flat.contains(&well_known::NEVER) {
            return well_known::NEVER;
        }
        if flat.contains(&well_known::ERROR) {
            return well_known::ERROR;
        }
        if flat.len() > 1 {
            let choices: Vec<Vec<TypeId>> = flat.iter().map(|m| self.choices(*m)).collect();
            if choices.iter().zip(&flat).any(|(choices, member)| choices.as_slice() != [*member]) {
                let whole = self.distribute(choices);
                self.record_crossed(whole, members);
                return whole;
            }
        }
        self.meet_all(&flat)
    }

    /// The members of `ty`, with those of the unions that its references name in their place: an alias that names itself
    /// stays a reference in its own members. `boolean` gives its two literals.
    fn choices(&mut self, ty: TypeId) -> Vec<TypeId> {
        let mut choices: Vec<TypeId> = Vec::new();
        let mut opened: Vec<TypeId> = Vec::new();
        let mut left = self.members(ty);
        left.reverse();
        while let Some(member) = left.pop() {
            let inner = if matches!(self.get(member), Type::Instance { .. }) { self.expand(member) } else { member };
            // A union that names itself adds nothing the second time.
            if opened.contains(&member) {
                continue;
            }
            if matches!(self.get(inner), Type::Union(_)) && opened.len() < MOST_OPENED {
                opened.push(member);
                left.extend(self.members(inner).into_iter().rev());
            } else if !choices.contains(&member) {
                choices.push(member);
            }
        }
        if choices.contains(&well_known::BOOLEAN) {
            choices.retain(|c| *c != well_known::BOOLEAN);
            choices.extend([well_known::TRUE, well_known::FALSE]);
        }
        choices
    }

    /// The intersection of members some of which are unions: the union of the intersections of one of the `choices` of
    /// each.
    fn distribute(&mut self, members: Vec<Vec<TypeId>>) -> TypeId {
        let mut chosen: Vec<Vec<TypeId>> = vec![Vec::new()];
        for choices in members {
            if chosen.len().saturating_mul(choices.len()) > LARGEST_PRODUCT {
                return well_known::ERROR;
            }
            chosen = chosen
                .iter()
                .flat_map(|parts| choices.iter().map(|c| parts.iter().copied().chain([*c]).collect()))
                .collect();
        }
        let parts: Vec<TypeId> = chosen.iter().map(|parts| self.meet_all(parts)).collect();
        self.union(&parts)
    }

    /// The intersection of members none of which is a union.
    fn meet_all(&mut self, members: &[TypeId]) -> TypeId {
        let mut kept: Vec<TypeId> = Vec::new();
        for member in members {
            let mut current = *member;
            let mut at = 0;
            while at < kept.len() {
                match self.meet(kept[at], current) {
                    Meeting::Nothing => return well_known::NEVER,
                    Meeting::Both => at += 1,
                    // What the two give may meet the others in turn.
                    Meeting::One(ty) => {
                        kept.remove(at);
                        current = ty;
                        at = 0;
                    }
                }
            }
            kept.push(current);
        }
        match kept.as_slice() {
            [] => well_known::UNKNOWN,
            [one] => *one,
            _ => self.intern(Type::Intersection(kept)),
        }
    }

    fn meet(&mut self, left: TypeId, right: TypeId) -> Meeting {
        if left == right {
            return Meeting::One(left);
        }
        if self.is_open(left) || self.is_open(right) {
            return Meeting::Both;
        }
        match (self.is_plain(left), self.is_plain(right)) {
            (true, true) => self.meet_plain(left, right),
            (true, false) => self.meet_object(left, right),
            (false, true) => self.meet_object(right, left),
            (false, false) => self.meet_objects(left, right),
        }
    }

    /// Whether what the type is comes later: a type parameter, or a type worked out from one.
    fn is_open(&self, id: TypeId) -> bool {
        match self.get(id) {
            Type::Template { parts, .. } => parts.iter().any(|part| self.waits(*part)),
            Type::Utility { .. } => self.recased_text(id).is_none(),
            ty => matches!(ty, Type::Param(_)),
        }
    }

    /// Whether what a type is comes later in some member of it: which properties it has is not known.
    #[must_use]
    pub fn waits(&self, id: TypeId) -> bool {
        self.members(id).into_iter().flat_map(|member| self.conjuncts(member)).any(|part| self.is_open(part))
    }

    /// Whether a type is a primitive.
    pub(crate) fn is_plain(&self, id: TypeId) -> bool {
        matches!(
            self.get(id),
            Type::String
                | Type::Template { .. }
                | Type::StringLiteral(_)
                | Type::Number
                | Type::Native(_)
                | Type::NumberLiteral(_)
                | Type::Boolean
                | Type::BooleanLiteral(_)
                | Type::BigInt
                | Type::BigIntLiteral(_)
                | Type::Symbol
                | Type::Null
                | Type::Undefined
                | Type::Void
                | Type::EnumMember { .. }
        )
    }

    /// A text and a template literal type: the text when the template has it, both together when that is not known yet.
    fn meet_template(&mut self, text: TypeId, template: TypeId) -> Option<Meeting> {
        if !matches!(self.get(template), Type::Template { .. }) {
            return None;
        }
        match self.get(text) {
            Type::Template { .. } => Some(Meeting::Both),
            Type::StringLiteral(_) if self.waits(template) => Some(Meeting::Both),
            Type::StringLiteral(_) => self.text_fits(text, template).then_some(Meeting::One(text)),
            _ => None,
        }
    }

    /// Two primitives: a literal and its primitive give the literal, a native type and `number` the native one, whose
    /// `typeof` is the same, a native type and one of its literals the literal, and `undefined` and `void` give `undefined`.
    fn meet_plain(&mut self, left: TypeId, right: TypeId) -> Meeting {
        if let Some(met) = self.meet_template(left, right).or_else(|| self.meet_template(right, left)) {
            return met;
        }
        let narrower = |one: TypeId, other: TypeId| match (self.get(one), self.get(other)) {
            (Type::StringLiteral(_) | Type::Template { .. }, Type::String)
            | (Type::NumberLiteral(_) | Type::Native(_), Type::Number)
            | (Type::BigIntLiteral(_), Type::BigInt)
            | (Type::BooleanLiteral(_), Type::Boolean)
            | (Type::Undefined, Type::Void) => true,
            (Type::NumberLiteral(bits), Type::Native(native)) => {
                native.takes_literal(crate::numeric::Literal::of_number(f64::from_bits(*bits))).is_ok()
            }
            (Type::EnumMember { value, .. }, wide) => *value == other || self.widened(*value) == Some(wide),
            _ => false,
        };
        if narrower(left, right) {
            Meeting::One(left)
        } else if narrower(right, left) {
            Meeting::One(right)
        } else {
            Meeting::Nothing
        }
    }

    /// The primitive of a literal.
    fn widened(&self, literal: TypeId) -> Option<&Type> {
        match self.get(literal) {
            Type::StringLiteral(_) => Some(&Type::String),
            Type::NumberLiteral(_) => Some(&Type::Number),
            _ => None,
        }
    }

    /// A primitive and an object type: `{}` takes any primitive but `null` and `undefined`, `object` none; a type with
    /// members marks the primitive.
    fn meet_object(&self, plain: TypeId, object: TypeId) -> Meeting {
        let nullish = matches!(self.get(plain), Type::Null | Type::Undefined | Type::Void);
        match self.get(object) {
            _ if nullish => Meeting::Nothing,
            Type::NonPrimitive => Meeting::Nothing,
            Type::Object { properties, calls } if properties.is_empty() && calls.is_empty() => Meeting::One(plain),
            _ => Meeting::Both,
        }
    }

    /// Two object types: their members together. An array, a class or an instance of a generic keeps its own type.
    fn meet_objects(&mut self, left: TypeId, right: TypeId) -> Meeting {
        for (one, other) in [(left, right), (right, left)] {
            let is_empty = matches!(self.get(one), Type::Object { properties, calls } if properties.is_empty() && calls.is_empty());
            if is_empty || *self.get(one) == Type::NonPrimitive {
                return Meeting::One(other);
            }
        }
        let (Type::Object { calls, .. }, Type::Object { calls: more, .. }) = (self.get(left), self.get(right)) else {
            return Meeting::Both;
        };
        let calls = calls.iter().chain(more).cloned().collect();
        let mut properties = self.declared_properties(left);
        for property in self.declared_properties(right) {
            let Some(at) = properties.iter().position(|p| p.name == property.name) else {
                properties.push(property);
                continue;
            };
            let Some(joined) = self.meet_property(&properties[at].clone(), property) else { return Meeting::Nothing };
            properties[at] = joined;
        }
        Meeting::One(self.object(properties, calls))
    }

    /// A property both sides of an intersection have; `None` when it tells the two apart, as different literals do.
    fn meet_property(&mut self, left: &Property, right: Property) -> Option<Property> {
        let ty = if left.ty == right.ty { left.ty } else { self.intersect(&[left.ty, right.ty]) };
        let discriminates = [left.ty, right.ty].iter().all(|ty| *ty != well_known::NEVER)
            && [left.ty, right.ty].iter().any(|ty| self.is_unit_type(*ty));
        if ty == well_known::NEVER && discriminates && !(left.optional && right.optional) {
            return None;
        }
        // No class has the private member of another.
        let is_private = [left.access, right.access].iter().any(|access| matches!(access, Access::Private(_)));
        if is_private && left.access != right.access {
            return None;
        }
        Some(Property {
            ty,
            optional: left.optional && right.optional,
            readonly: left.readonly && right.readonly,
            access: if left.access == Access::Public { right.access } else { left.access },
            ..right
        })
    }

    /// Whether every member of a type has one value.
    pub(crate) fn is_unit_type(&self, id: TypeId) -> bool {
        self.members(id).into_iter().all(|m| {
            matches!(
                self.get(m),
                Type::StringLiteral(_)
                    | Type::NumberLiteral(_)
                    | Type::BigIntLiteral(_)
                    | Type::BooleanLiteral(_)
                    | Type::Boolean
                    | Type::EnumMember { .. }
                    | Type::Null
                    | Type::Undefined
            )
        })
    }

    /// The members of an intersection, or the type itself.
    #[must_use]
    pub fn conjuncts(&self, id: TypeId) -> Vec<TypeId> {
        match self.get(id) {
            Type::Intersection(members) => members.clone(),
            _ => vec![id],
        }
    }

    /// Whether the intersection `ty` has a type of the program by its name, whose members nobody reads from there.
    #[must_use]
    pub fn names_in_intersection(&self, ty: TypeId) -> bool {
        let Type::Intersection(members) = self.get(ty) else { return false };
        members.iter().any(|member| matches!(self.get(*member), Type::Instance { .. }))
    }

    /// An intersection with the types that it names replaced by what they stand for: `C & Claims` with an interface for
    /// `C` is one object type, as when the program writes that interface there.
    pub fn with_opened_parts(&mut self, ty: TypeId) -> TypeId {
        if !self.names_in_intersection(ty) {
            return ty;
        }
        let opened: Vec<TypeId> = self.conjuncts(ty).into_iter().map(|member| self.expand(member)).collect();
        self.intersect(&opened)
    }

    /// What the type parameters of an intersection leave known of it: each of them is what its constraint is.
    pub fn constrained(&mut self, members: &[TypeId]) -> TypeId {
        let known: Vec<TypeId> = members
            .iter()
            .map(|m| match self.get(*m) {
                Type::Param(param) => self.constraint(*param).filter(|c| c != m).unwrap_or(well_known::UNKNOWN),
                _ => *m,
            })
            .collect();
        let known: Vec<TypeId> = known.into_iter().map(|m| self.expand(m)).collect();
        self.intersect(&known)
    }
}

impl Checker {
    /// The property `name` of the intersection `whole`: of the types it has in the members that have it, together. The
    /// `this` of a member is the intersection.
    pub(crate) fn intersection_property(&mut self, whole: TypeId, members: &[TypeId], name: &str) -> Option<TypeId> {
        let mut found: Vec<TypeId> = Vec::new();
        for member in members {
            let seen = self.seen_from(*member, whole);
            // Beside another type, what a parameter stands for is neither `null` nor `undefined`.
            let seen = match *self.types.get(seen) {
                Type::Param(param) => self.types.constraint(param).map_or(seen, |bound| self.non_null(bound)),
                _ => seen,
            };
            found.extend(self.property(seen, name));
        }
        found.dedup();
        match found.as_slice() {
            [] => None,
            [one] => Some(*one),
            _ => Some(self.types.intersect(&found)),
        }
    }

    /// An intersection with the program's types it names replaced by what they stand for, as one type when they make one.
    pub(crate) fn put_together(&mut self, ty: TypeId) -> TypeId {
        let Type::Intersection(members) = self.types.get(ty).clone() else { return ty };
        let opened: Vec<TypeId> = members.into_iter().map(|m| self.opened(m)).collect();
        self.types.intersect(&opened)
    }
}
