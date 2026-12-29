//! The keys of `HashMap` and `HashSet` (023 FR-003): the hash and the equality that the declared type of a key gives.
//! Two tuples, or two objects of a type without a class, are the same key when their elements or properties are. An
//! object with the methods of `Hashable` says it itself, through a function of the module. Any other value is a key as
//! in a `Map`. A type that contains itself is no key (`type::not-hashable`), so reading the parts always ends.

use rtc_ir::inst::{BinaryOp, FloatCond, Op};
use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Type as Checked, TypeId};

use crate::context::{FunctionCx, Lower};

/// The methods of `Hashable`.
const METHODS: [&str; 2] = ["hash", "equals"];
/// The hash of an object without properties, and what the hashes of the parts are joined to.
const START: i64 = 8;

/// How deep the types of a key may nest: a generic type that names itself with other arguments never ends.
const MAX_DEPTH: usize = 32;

/// The types a key may have, and what an object that says it itself is asked with.
#[derive(Clone)]
pub(crate) struct Key<'a> {
    pub types: Vec<TypeId>,
    /// The types of what it is a part of.
    inside: Vec<Vec<TypeId>>,
    /// The function of the module for an object with all of `methods`. Its value is made only where it is called.
    own: &'a Expr,
    methods: &'static [&'static str],
    pub span: Span,
}

/// What an object is as a key.
pub(crate) enum Parts {
    /// It has the methods.
    Own,
    /// The names of its properties.
    Properties(Vec<String>),
}

impl<'a> Key<'a> {
    pub fn new(types: Vec<TypeId>, own: &'a Expr, methods: &'static [&'static str], span: Span) -> Self {
        Self { types, inside: Vec::new(), own, methods, span }
    }

    /// A part of the key, of one of the types `types`.
    pub fn of(&self, types: Vec<TypeId>) -> Self {
        let inside = self.inside.iter().chain([&self.types]).cloned().collect();
        Self { types, inside, ..self.clone() }
    }

    /// Whether the type contains itself: reading its parts would not end.
    pub fn is_endless(&self) -> bool {
        self.inside.contains(&self.types) || self.inside.len() > MAX_DEPTH
    }
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `keyHash`, with a key, the function for an object of `Hashable` and the secret, or of
    /// `isSameKey`, with two keys and the function.
    pub fn about_key(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let types = self.cx.given(span).first().map(|ty| self.cx.concrete(*ty));
        let Some(types) = types.map(|ty| self.cx.type_members(ty)) else {
            return self.fail(span, "the hash of a key of no type");
        };
        match (name, args) {
            ("keyHash", [key, own, secret]) => {
                let key = self.expr(key)?;
                let secret = self.secret(Some(secret))?;
                let hash = self.key_hash(key, secret, &Key::new(types, own, &METHODS, span))?;
                Ok(self.as_number(hash))
            }
            (_, [one, other, own]) => {
                let (one, other) = (self.expr(one)?, self.expr(other)?);
                self.same_key(one, other, &Key::new(types, own, &METHODS, span))
            }
            _ => self.fail(span, "the arguments of a function of keys"),
        }
    }

    fn key_hash(&mut self, value: Value, secret: Value, key: &Key<'_>) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) => {
                self.per_member(value, &Type::I32, |f, inner, _| f.key_hash(inner, secret, key).map(Some))
            }
            // As a `number` it would lose its last bits.
            Type::I64 | Type::U64 => {
                let word = self.widened(value, &Type::I64);
                Ok(self.call_runtime("rt_integer_hash", vec![word, secret]))
            }
            ty if self.cx.is_tuple(&ty) && !key.is_endless() => {
                let mut hash = self.int(Type::I32, START);
                for (position, part) in self.positions(value, key.span)?.into_iter().enumerate() {
                    let part = self.key_hash(part, secret, &key.of(self.key_elements(&key.types, &ty, position)))?;
                    hash = self.call_runtime("rt_hash_join", vec![hash, part, secret]);
                }
                Ok(hash)
            }
            Type::Ptr => match self.hashed_parts(key)? {
                Parts::Own => {
                    let secret = self.as_number(secret);
                    let hash = self.own_key(&[value, secret], key)?;
                    Ok(self.int32_of(hash))
                }
                Parts::Properties(names) => {
                    let mut hash = self.int(Type::I32, START);
                    for name in names {
                        let part = self.key_part(value, key, &name)?;
                        let part = self.key_hash(part, secret, &key.of(self.key_property(&key.types, &name)))?;
                        hash = self.call_runtime("rt_hash_join", vec![hash, part, secret]);
                    }
                    Ok(hash)
                }
            },
            ty if ty.is_object() => self.fail(key.span, format!("a key of type {ty}")),
            _ => self.hash_of(value, secret, key.span),
        }
    }

    /// Whether two values of one type are the same key.
    fn same_key(&mut self, one: Value, other: Value, key: &Key<'_>) -> Lower<Value> {
        match self.ty(one) {
            Type::Union(_) => self.per_member(one, &Type::I1, |f, inner, member| {
                let (join, out) = f.join(Type::I1);
                let holds = f.holds(other, |ty| ty == member);
                f.and_then(holds, join);
                let other = f.payload(other, member);
                let same = f.same_key(inner, other, key)?;
                f.body.jump_with(join, same);
                f.body.go_to(join);
                Ok(Some(out))
            }),
            ty if ty.is_float() => {
                let equal = self.strict_equal(one, other, key.span)?;
                let [one, other] = [one, other].map(|number| self.float(FloatCond::Ne, number, number));
                let are_nan = self.binary(BinaryOp::Band, one, other, Type::I1);
                Ok(self.binary(BinaryOp::Bor, equal, are_nan, Type::I1))
            }
            ty if self.cx.is_tuple(&ty) && !key.is_endless() => {
                let (ones, others) = (self.positions(one, key.span)?, self.positions(other, key.span)?);
                let (join, out) = self.join(Type::I1);
                for (position, (one, other)) in ones.into_iter().zip(others).enumerate() {
                    let same = self.same_key(one, other, &key.of(self.key_elements(&key.types, &ty, position)))?;
                    self.and_then(same, join);
                }
                Ok(self.all_same(join, out))
            }
            Type::Ptr => match self.hashed_parts(key)? {
                Parts::Own => self.own_key(&[one, other], key),
                Parts::Properties(names) => {
                    let (join, out) = self.join(Type::I1);
                    for name in names {
                        let of = key.of(self.key_property(&key.types, &name));
                        let one = self.key_part(one, key, &name)?;
                        let other = self.key_part(other, key, &name)?;
                        let same = self.same_key(one, other, &of)?;
                        self.and_then(same, join);
                    }
                    Ok(self.all_same(join, out))
                }
            },
            ty if ty.is_object() => self.fail(key.span, format!("a key of type {ty}")),
            _ => self.strict_equal(one, other, key.span),
        }
    }

    /// Goes on when `same` holds, and jumps to `join` with `false` when it does not.
    pub fn and_then(&mut self, same: Value, join: BlockId) {
        let (next, differs) = (self.body.block(), self.body.block());
        self.body.branch(same, next, differs);
        self.body.go_to(differs);
        let no = self.boolean(false);
        self.body.jump_with(join, no);
        self.body.go_to(next);
    }

    /// `out`, the parameter of `join`, which is `true` here.
    fn all_same(&mut self, join: BlockId, out: Value) -> Value {
        let yes = self.boolean(true);
        self.body.jump_with(join, yes);
        self.body.go_to(join);
        out
    }

    /// The call of the function of the module for `args`, whose keys have the methods of `Hashable`.
    pub fn own_key(&mut self, args: &[Value], key: &Key<'_>) -> Lower<Value> {
        self.call_module_function(key.own, args, key.span)
    }

    /// The call of `function`, a function of the module.
    pub fn call_module_function(&mut self, function: &Expr, values: &[Value], span: Span) -> Lower<Value> {
        let closure = self.expr(function)?;
        let Type::Closure(signature) = self.ty(closure) else {
            return self.fail(span, "the function of the module for these values");
        };
        let taken = values.iter().zip(&signature.params);
        let args = taken.map(|(value, ty)| self.convert(*value, ty, span)).collect::<Lower<Vec<_>>>()?;
        Ok(self.call_op(Op::CallIndirect { closure, args }, signature.ret.clone()))
    }

    /// What an object of `key` is hashed by.
    fn hashed_parts(&self, key: &Key<'_>) -> Lower<Parts> {
        self.key_parts(key).map_or_else(|| self.fail(key.span, "a key of a type that is not hashable"), Ok)
    }

    /// What an object of `key` is. A union has one type with the methods, or only types without them. None for any
    /// other type, and for one that contains itself.
    pub fn key_parts(&self, key: &Key<'_>) -> Option<Parts> {
        let types = self.cx.shared.types.borrow();
        let objects = key.types.iter().filter(|ty| matches!(types.get(**ty), Checked::Object { .. }));
        let mut names: Vec<String> = Vec::new();
        let (mut count, mut own, mut is_class) = (0, 0, false);
        for ty in objects {
            let properties = types.declared_properties(*ty);
            count += 1;
            own += usize::from(key.methods.iter().all(|name| properties.iter().any(|p| p.name == *name)));
            is_class |= types.is_of_class(*ty);
            for property in properties {
                if !names.contains(&property.name) {
                    names.push(property.name);
                }
            }
        }
        match (count, own) {
            (1, 1) => Some(Parts::Own),
            (1.., 0) if !is_class && !key.is_endless() => Some(Parts::Properties(names)),
            _ => None,
        }
    }

    /// The property `name` of `object`: `undefined` too when a type of the key does not have it.
    pub fn key_part(&mut self, object: Value, key: &Key<'_>, name: &str) -> Lower<Value> {
        let having = self.cx.properties(&key.types, name).len();
        let types = self.cx.shared.types.borrow();
        let objects = key.types.iter().filter(|ty| matches!(types.get(**ty), Checked::Object { .. })).count();
        drop(types);
        let Some(ty) = self.property_type(&key.types, name, key.span)? else {
            return self.fail(key.span, format!("the member `{name}`"));
        };
        let ty = if having < objects { self.cx.union(&[ty, Type::Undefined]) } else { ty };
        self.read_property_as(object, (&key.types, name), (&ty, key.span))
    }

    /// The types of the property `name` of a key.
    pub fn key_property(&self, types: &[TypeId], name: &str) -> Vec<TypeId> {
        let properties = self.cx.properties(types, name);
        properties.iter().flat_map(|property| self.cx.type_members(property.ty)).collect()
    }

    /// The types of the element at `position` of the tuples among `types` that are held as `held`.
    pub fn key_elements(&self, types: &[TypeId], held: &Type, position: usize) -> Vec<TypeId> {
        let size = self.cx.tuple_size(held);
        let is_held = |ty: &&TypeId| match self.cx.structure(**ty) {
            Checked::Tuple { elements, .. } => Some(elements.len()) == size,
            _ => false,
        };
        let tuples: Vec<TypeId> = types.iter().filter(is_held).copied().collect();
        let elements = self.cx.element_types(&tuples, position);
        elements.into_iter().flat_map(|ty| self.cx.type_members(ty)).collect()
    }
}
