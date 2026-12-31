//! Shapes: the fixed layout of every object literal, class and tuple of the program, and how a member
//! is read through a type. Two object types with the same fields in the same order share a shape when each field holds the
//! same kinds of values: one that holds a text is never of the shape of one that holds an object there. Object types are
//! structural, so a value of a type may have a wider shape than the type's own: [`Shapes::access`] tells whether one
//! offset serves every value a type admits or the read goes by the shape id of the object.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_swc::ast::{ClassMember, Expr, Lit, ObjectLit, Pat, Prop, PropOrSpread, RestPat};
use rtc_swc::common::{BytePos, Span};
use rtc_types::intern::{Interner, Place, Property, Type, TypeId, is_signature_key, well_known};

use crate::collect::{constructor_param, field_name};
use crate::compat::{Kinds, admits, kinds_in};
use crate::inherited::{self, rest_properties};
use crate::key_order::in_written_order;
use crate::layout::{Absence, Field, FieldSpec, Layout};
use crate::model::{ClassId, ClassInfo, FunctionKind, Model, Named, Node, key_name};
use crate::mono::given;
use crate::natives::{BRANCH_OF, RECORD_OF, TOLD};
use crate::repr::Repr;
use crate::rows;
use crate::subst::{Env, apply, open};
use crate::text_forms::{asked_of_texts, named_properties};
use crate::unset_fields::Fields;
use crate::uses::CallSite;
use crate::validated::{self, Asked, Kind};

/// The index of a shape in [`Shapes::shapes`].
pub type ShapeId = usize;

/// The start of the name of the field that points to the environment of a class written in a function, which ends in
/// the id of the class.
pub const CLASS_FIELD: &str = "@class.";
/// The field of an error that holds its stack trace, or null: the runtime writes it (`contracts/layouts.md`).
pub const TRACE_FIELD: &str = "@trace";
/// The prefix of the field that holds the getter of an accessor of an object literal.
pub const GETTER: &str = "get ";
/// The method that gives the iterator of an object, the only property of an `Iterable`.
const ITERATOR: &str = "[Symbol.iterator]";
/// The prefix of the field that holds its setter.
pub const SETTER: &str = "set ";

/// The shape of an object.
#[derive(Clone, Debug)]
pub struct Shape {
    /// The class of its objects, or none for literals and tuples.
    pub class: Option<ClassId>,
    /// The type arguments of a generic class.
    pub args: Vec<TypeId>,
    /// Its layout.
    pub layout: Layout,
    /// The properties its objects have, methods included. The objects that share a shape hold the same kinds of values
    /// in each field, and each property has here the types of all of them: it is the one type that code sees them with.
    pub properties: Vec<Property>,
}

/// The class of the objects of a shape, with its type arguments.
type Owner = (ClassId, Vec<TypeId>);

/// What two objects share when they have one shape: their class with its type arguments, since its methods may differ
/// from one instantiation to another, whether they have a vtable pointer, their fields level by level, the kinds of
/// values that each field holds, and the types of those that are read by the type they were made with
/// ([`is_read_as_made`]).
type ShapeKey = (Option<Owner>, bool, Vec<Vec<FieldSpec>>, Vec<Kinds>, Vec<TypeId>);

/// How a member of a value is reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldAccess {
    /// Every value of the type holds it at the same place.
    Fixed(Field),
    /// The place depends on the shape id of the object: the shapes that hold it, each with its place.
    ByShape(Vec<(ShapeId, Field)>),
    /// No object of the program has the field: a method, or a member of the standard library.
    None,
}

/// The members of a union, each with its shape.
pub type Branches = Vec<(TypeId, ShapeId)>;

/// The shapes of a program.
#[derive(Clone, Debug, Default)]
pub struct Shapes {
    /// The shapes, by id.
    pub shapes: Vec<Shape>,
    /// The shape of each class, with the type arguments of a generic one.
    pub classes: BTreeMap<(ClassId, Vec<TypeId>), ShapeId>,
    /// The shape of each object literal, with the type arguments in force where it is generic code.
    pub literals: BTreeMap<(Node, Vec<TypeId>), ShapeId>,
    /// The shape of what each rest of an object pattern makes, by the node of the rest.
    pub rests: BTreeMap<(Node, Vec<TypeId>), ShapeId>,
    /// The shape of what each call of [`RECORD_OF`] makes.
    pub records: BTreeMap<(Node, Vec<TypeId>), ShapeId>,
    /// The members of the union that each call of [`BRANCH_OF`] makes one of, each with its shape.
    pub branches: BTreeMap<(Node, Vec<TypeId>), Branches>,
    /// The shape of the objects that a validator or the call of a type guard makes of each object type.
    pub validated: BTreeMap<TypeId, ShapeId>,
    by_fields: HashMap<ShapeKey, ShapeId>,
    /// The fields that the program may read before they have a value.
    pub unset: Fields,
    chains: BTreeMap<ShapeId, Chain>,
    /// The optional fields that the program assigns to objects of classes.
    added: Vec<Added>,
    /// Those that it assigns to the objects of no class, made without them.
    written: BTreeSet<(ShapeId, String)>,
}

/// What the shape of a class was made from.
#[derive(Clone, Debug)]
struct Chain {
    /// The class and its ancestors, the root first, with the fields of each one.
    levels: Vec<(ClassId, Vec<FieldSpec>)>,
    /// How many of them are classes of errors that the runtime makes objects of too: they keep their fields.
    fixed: usize,
    /// How many properties the class has.
    properties: usize,
}

/// An optional field that the program assigns to objects of classes that do not have it.
#[derive(Clone, Debug)]
struct Added {
    spec: FieldSpec,
    property: Property,
    classes: BTreeSet<ClassId>,
}

impl Chain {
    /// Whether the class declares the field `name`, or one that it extends does.
    fn has(&self, name: &str) -> bool {
        self.levels.iter().flat_map(|(_, level)| level).any(|field| field.name == name)
    }

    /// The fields that `added` gives to the class, each with its level: the one of the first ancestor that gets it, so
    /// that a class and the ones that extend it have it at the same place.
    fn places<'a>(&self, added: &'a [Added]) -> Vec<(usize, &'a Added)> {
        let mut places: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for (order, one) in added.iter().enumerate() {
            let level = self.levels.iter().position(|(class, _)| one.classes.contains(class));
            if let Some(level) = level.filter(|_| !self.has(&one.spec.name)) {
                let place = places.entry(&one.spec.name).or_insert((level, order));
                *place = (*place).min((level, order));
            }
        }
        let mut places: Vec<(usize, usize)> = places.into_values().collect();
        places.sort_by_key(|(_, order)| *order);
        places.into_iter().map(|(level, order)| (level, &added[order])).collect()
    }
}

impl Shapes {
    fn add(
        &mut self,
        types: &mut Interner,
        owner: Option<Owner>,
        vtable: bool,
        levels: Vec<Vec<FieldSpec>>,
        properties: Vec<Property>,
    ) -> ShapeId {
        let layout = Layout::new(&levels, vtable);
        let next = self.shapes.len();
        let (mut kinds, mut as_made) = (Vec::new(), Vec::new());
        for property in &properties {
            let mut fields = member(&layout, &property.name).peekable();
            if fields.peek().is_none() {
                continue;
            }
            kinds.push(kinds_in(types, property.ty));
            if fields.any(|f| f.repr.has_closure()) || is_read_as_made(types, property.ty) {
                as_made.push(property.ty);
            }
        }
        let id = *self.by_fields.entry((owner.clone(), vtable, levels, kinds, as_made)).or_insert(next);
        if id == next {
            let (class, args) = owner.map_or((None, Vec::new()), |(class, args)| (Some(class), args));
            self.shapes.push(Shape { class, args, layout, properties });
            return id;
        }
        for property in properties {
            let known = self.shapes[id].properties.iter_mut().find(|p| p.name == property.name);
            if let Some(known) = known {
                known.ty = types.union(&[known.ty, property.ty]);
            }
        }
        id
    }

    /// The shape of an object type or a tuple; none for a type whose values are not laid out by it.
    pub fn of_type(&mut self, types: &mut Interner, ty: TypeId) -> Option<ShapeId> {
        let ty = open(types, ty);
        let properties = match types.get(ty) {
            Type::Object { calls, .. } if calls.is_empty() => types.declared_properties(ty),
            Type::Tuple { elements, .. } => {
                elements.iter().enumerate().map(|(i, e)| Property::new(i.to_string(), *e)).collect()
            }
            _ => return None,
        };
        let level = properties.iter().map(|p| field(types, &p.name, p.ty, p.optional)).collect();
        Some(self.add(types, None, false, vec![level], properties))
    }

    /// The shape of the object literal `object` of `file`, whose type is `ty`: the one of the object type it is
    /// checked against, with a pair of functions for each accessor.
    pub fn of_literal(
        &mut self,
        model: &Model<'_>,
        types: &mut Interner,
        (file, literal, object): (usize, &Expr, &ObjectLit),
        env: &Env,
    ) -> ShapeId {
        let key = (Node::new(file, object.span), env.iter().map(|(_, ty)| *ty).collect::<Vec<_>>());
        if let Some(id) = self.literals.get(&key) {
            return *id;
        }
        let written = literal_names(model, file, object);
        let replaced = replaced_accessors(model, types, (file, object), env);
        let properties = literal_properties(model, types, (file, literal, object), env);
        let mut level = Vec::new();
        for property in &properties {
            let is_accessor = !replaced.contains(&property.name);
            let accessors =
                written.iter().filter(|(n, k)| is_accessor && *n == property.name && *k != FunctionKind::Function);
            let before = level.len();
            for (name, kind) in accessors {
                let prefix = if *kind == FunctionKind::Getter { GETTER } else { SETTER };
                level.push(FieldSpec { name: format!("{prefix}{name}"), repr: Repr::Closure, absence: Absence::Never });
            }
            if level.len() == before {
                level.push(field(types, &property.name, property.ty, property.optional));
            }
        }
        let id = self.add(types, None, false, vec![level], properties);
        self.literals.insert(key, id);
        id
    }

    /// The shape of the object the rest `rest` of a pattern of `file` makes: the one of the type of its name.
    pub fn of_rest(&mut self, model: &Model<'_>, types: &mut Interner, (file, rest): (usize, &RestPat), env: &Env) {
        let Some(ty) = rest_type(model, file, rest) else { return };
        let ty = apply(types, ty, env);
        let copied = rest_properties(types, ty);
        let made = if copied.iter().any(|p| inherited::is_inherited(&p.name)) {
            let level = copied.iter().map(|p| field(types, &p.name, p.ty, p.optional)).collect();
            Some(self.add(types, None, false, vec![level], copied))
        } else {
            self.of_type(types, ty)
        };
        if let Some(id) = made {
            self.rests.insert((Node::new(file, rest.span), env.iter().map(|(_, ty)| *ty).collect()), id);
        }
    }

    /// The shape of the object that `call` makes, when it is one of [`RECORD_OF`]: the one of its type argument. One of
    /// [`BRANCH_OF`] makes an object of a member of its own.
    pub fn of_record(&mut self, model: &Model<'_>, types: &mut Interner, call: &CallSite<'_>, env: &Env) {
        let named = call.callee().and_then(|callee| model.named(call.node.file, callee));
        let Some(Named::Native(name)) = named else { return };
        if name != RECORD_OF && name != BRANCH_OF {
            return;
        }
        let span = Span { lo: BytePos(call.node.lo), hi: BytePos(call.node.hi) };
        let Some(made) = given(model, types, (call.node.file, span), env).first().copied() else { return };
        let key = (call.node, env.iter().map(|(_, ty)| *ty).collect());
        if name == RECORD_OF {
            if let Some(id) = self.of_type(types, made) {
                self.records.insert(key, id);
            }
            return;
        }
        let made = open(types, made);
        let members = if let Type::Union(members) = types.get(made) { members.clone() } else { vec![made] };
        let shaped = members.into_iter().filter_map(|member| Some((member, self.of_type(types, member)?))).collect();
        self.branches.insert(key, shaped);
    }

    /// The shapes of what `call` makes when it validates a value: a type guard, a native of `rt:validate`, or
    /// `told`.
    pub fn of_validated(&mut self, model: &Model<'_>, types: &mut Interner, call: &CallSite<'_>, env: &Env) {
        let Some(callee) = call.callee() else { return };
        let span = Span { lo: BytePos(call.node.lo), hi: BytePos(call.node.hi) };
        let told = match model.named(call.node.file, callee) {
            Some(Named::Native(name)) if name == validated::FROM_VALUES => {
                for ty in given(model, types, (call.node.file, span), env) {
                    self.of_values(model, types, ty);
                }
                None
            }
            Some(Named::Native(name)) if rows::NATIVES.contains(&name.as_str()) => {
                let types_of_row = given(model, types, (call.node.file, span), env);
                return self.of_row(model, types, &types_of_row);
            }
            Some(Named::Native(name)) if validated::takes_type(&name) => {
                let told = given(model, types, (call.node.file, span), env).first().copied();
                if name == validated::FROM_TEXTS {
                    self.of_no_texts(model, types, told);
                }
                told
            }
            Some(Named::Native(name)) if name == TOLD => {
                match given(model, types, (call.node.file, span), env).as_slice() {
                    [from, told] if validated::is_made_from(types, *from, *told) => Some(*told),
                    _ => None,
                }
            }
            _ => validated::guarded(model, types, (call.node.file, callee, span), env).map(|(_, ty)| ty),
        };
        if let Some(ty) = told {
            self.of_reached(model, types, ty);
        }
    }

    /// The shape of a row of `rt:sql`, whose type and the type of the classes of the database are `given`, and those of
    /// the objects inside that come as JSON.
    fn of_row(&mut self, model: &Model<'_>, types: &mut Interner, given: &[TypeId]) {
        let [row, classes] = given else { return };
        if let Some(id) = self.of_type(types, *row) {
            self.validated.insert(*row, id);
        }
        for property in types.declared_properties(*row) {
            if let Ok(column) = rows::column(model.program, types, property.ty, *classes)
                && column.held == rows::Held::Json
            {
                self.of_reached(model, types, column.ty);
            }
        }
    }

    /// The shapes of the objects that a validated value of type `ty` has.
    fn of_reached(&mut self, model: &Model<'_>, types: &mut Interner, ty: TypeId) {
        let Ok(inside) = validated::reached_with(model.program, types, ty, validated::Classes::Taken) else { return };
        for asked in inside.iter().filter(|asked| matches!(asked.kind, Kind::Object(_))) {
            if let Some(id) = self.of_type(types, asked.ty) {
                self.validated.insert(asked.ty, id);
            }
        }
    }

    /// The shape of the object of type `ty` that is made of texts, when it has no properties.
    fn of_no_texts(&mut self, model: &Model<'_>, types: &mut Interner, ty: Option<TypeId>) {
        let Some(ty) = ty else { return };
        let asked = asked_of_texts(model.program, types, ty);
        if matches!(asked, Ok(Asked { kind: Kind::Object(properties), .. }) if properties.is_empty()) {
            self.of_values(model, types, ty);
        }
    }

    /// The shape of the `ty` that is made of values of any type.
    fn of_values(&mut self, model: &Model<'_>, types: &mut Interner, ty: TypeId) {
        let ty = open(types, ty);
        let properties = named_properties(model.program, types, ty);
        let level = properties.iter().map(|p| field(types, &p.name, p.ty, p.optional)).collect();
        let id = self.add(types, None, false, vec![level], properties);
        self.validated.insert(ty, id);
    }

    /// The shape of the instances of `class` with the type arguments `env` gives its parameters.
    pub fn of_class(&mut self, model: &Model<'_>, types: &mut Interner, class: ClassId, env: &Env) -> ShapeId {
        let key = (class, env.iter().map(|(_, ty)| *ty).collect::<Vec<_>>());
        if let Some(id) = self.classes.get(&key) {
            return *id;
        }
        let instance = apply(types, model.program.classes[class].instance, env);
        let properties = types.declared_properties(instance);
        let mut levels: Vec<Vec<FieldSpec>> = Vec::new();
        let classes: Vec<ClassId> = model.ancestry(class).into_iter().rev().collect();
        for &ancestor in &classes {
            let mut level: Vec<FieldSpec> = Vec::new();
            if model.classes[ancestor].as_ref().is_some_and(|info| info.is_local) {
                let name = format!("{CLASS_FIELD}{ancestor}");
                level.push(FieldSpec { name, repr: Repr::Pointer, absence: Absence::Never });
            }
            for own in own_fields(model, ancestor) {
                let known = |f: &FieldSpec| f.name == own.name;
                // A field declared again keeps the place its superclass gave it.
                if level.iter().chain(levels.iter().flatten()).any(known) {
                    continue;
                }
                let found = properties.iter().find(|p| p.name == own.name).filter(|p| p.ty != well_known::ERROR);
                let ty = found.map(|p| p.ty).or(own.value).unwrap_or(well_known::ERROR);
                let ty = apply(types, ty, env);
                let spec = field(types, &own.name, ty, own.optional);
                let is_unset = self.unset.contains(&(ancestor, own.name)) && !starts_undefined(types, ty);
                let absence = if is_unset { Absence::Unset } else { spec.absence };
                level.push(FieldSpec { absence, ..spec });
            }
            if is_error(model, ancestor) {
                level.push(FieldSpec { name: TRACE_FIELD.to_owned(), repr: Repr::Pointer, absence: Absence::Never });
            }
            levels.push(level);
        }
        let is_fixed = |class: &&ClassId| model.program.declares_errors(model.program.classes[**class].file);
        let chain = Chain {
            fixed: classes.iter().take_while(is_fixed).count(),
            properties: properties.len(),
            levels: classes.into_iter().zip(levels.iter().cloned()).collect(),
        };
        let id = self.add(types, Some(key.clone()), needs_vtable(model, class), levels, properties);
        self.chains.insert(id, chain);
        self.classes.insert(key, id);
        id
    }

    /// Gives a place to the optional field `name`, of type `ty`, in every object that a value of type `receiver` may
    /// be and that was made without it: the program assigns it through that type. The errors of the runtime get none.
    pub fn add_optional(&mut self, types: &mut Interner, receiver: TypeId, name: &str, ty: TypeId) {
        let admitted = admits(types, receiver);
        let spec = field(types, name, ty, true);
        let property = Property { optional: true, ..Property::new(name, ty) };
        let mut classes = BTreeSet::new();
        let taken = self.with_method(name);
        for (id, shape) in self.shapes.iter_mut().enumerate() {
            if !admitted.object(types, &shape.properties) {
                continue;
            }
            if let Some(chain) = self.chains.get(&id) {
                let class = chain.levels[chain.fixed..].last().filter(|_| !chain.has(name)).map(|(class, _)| *class);
                classes.extend(class.filter(|class| !taken.contains(class)));
                continue;
            }
            if let Some(known) = shape.layout.field(name).filter(|_| self.written.contains(&(id, name.to_owned()))) {
                // Another type assigns it too: the field holds what either of them gives.
                let is_same = (&known.repr, known.absence) == (&spec.repr, spec.absence);
                let known = shape.properties.iter_mut().find(|p| is_same && p.name == name);
                if let Some(known) = known {
                    known.ty = types.union(&[known.ty, ty]);
                }
                continue;
            }
            if member(&shape.layout, name).next().is_some() {
                continue;
            }
            self.written.insert((id, name.to_owned()));
            shape.layout.extend(std::slice::from_ref(&spec));
            shape.properties.push(property.clone());
        }
        if classes.is_empty() {
            return;
        }
        match self.added.iter_mut().find(|one| one.spec == spec) {
            Some(known) => {
                known.classes.extend(classes);
                known.property.ty = types.union(&[known.property.ty, ty]);
            }
            None => self.added.push(Added { spec, property, classes }),
        }
        self.place_added();
    }

    /// The classes where `name` is a method, with their ancestors: a field of that name would hide the method.
    fn with_method(&self, name: &str) -> BTreeSet<ClassId> {
        let has_method = |id: ShapeId, chain: &Chain| {
            !chain.has(name) && self.shapes[id].properties[..chain.properties].iter().any(|p| p.name == name)
        };
        let chains = self.chains.iter().filter(|(id, chain)| has_method(**id, chain));
        chains.flat_map(|(_, chain)| chain.levels.iter().map(|(class, _)| *class)).collect()
    }

    /// Lays out the classes again with the fields that the program adds to them.
    fn place_added(&mut self) {
        for (id, chain) in &self.chains {
            let mut levels: Vec<Vec<FieldSpec>> = chain.levels.iter().map(|(_, level)| level.clone()).collect();
            let shape = &mut self.shapes[*id];
            shape.properties.truncate(chain.properties);
            for (level, one) in chain.places(&self.added) {
                levels[level].push(one.spec.clone());
                shape.properties.push(one.property.clone());
            }
            shape.layout = Layout::new(&levels, shape.layout.vtable);
        }
    }

    /// Gives a place to `name`, assigned in a value of type `receiver`, when the type has it as optional.
    pub fn add_written(&mut self, types: &mut Interner, receiver: TypeId, name: &str) {
        for member in types.members(receiver) {
            let object = open(types, member);
            let written = types.declared_properties(object).into_iter().find(|p| p.name == name && p.optional);
            if let Some(property) = written {
                self.add_optional(types, object, name, property.ty);
            }
        }
    }

    /// The shapes that a value of one of the types `receivers` may have.
    #[must_use]
    pub fn admitted(&self, types: &Interner, receivers: &[TypeId]) -> Vec<ShapeId> {
        let admitted: Vec<_> = receivers.iter().map(|receiver| admits(types, *receiver)).collect();
        let shapes = self.shapes.iter().enumerate();
        shapes.filter(|(_, s)| admitted.iter().any(|a| a.object(types, &s.properties))).map(|(id, _)| id).collect()
    }

    /// How `name` is reached in a value of type `receiver`.
    #[must_use]
    pub fn access(&self, types: &Interner, receiver: TypeId, name: &str) -> FieldAccess {
        let (mut places, absent) = self.places(&self.admitted(types, &[receiver]), &[name]);
        match places.first() {
            None => FieldAccess::None,
            Some((_, first)) if !absent && places.iter().all(|(_, f)| f == first) => {
                FieldAccess::Fixed(places.swap_remove(0).1)
            }
            Some(_) => FieldAccess::ByShape(places),
        }
    }

    /// Those of the shapes `admitted` that hold one of the fields `names`, each with its place, and whether some other
    /// one holds none.
    #[must_use]
    pub fn places(&self, admitted: &[ShapeId], names: &[&str]) -> (Vec<(ShapeId, Field)>, bool) {
        let mut places = Vec::new();
        let mut absent = false;
        for &id in admitted {
            match names.iter().find_map(|name| self.shapes[id].layout.field(name)) {
                Some(field) => places.push((id, field.clone())),
                None => absent = true,
            }
        }
        (places, absent)
    }
}

/// Whether what a value of type `ty` holds is read by the type it was made with: a list, a promise or an `Iterable`
/// holds its values as its own type says, so the objects of one shape have it with one type.
fn is_read_as_made(types: &mut Interner, ty: TypeId) -> bool {
    let ty = types.expand(ty);
    types.members(ty).into_iter().any(|member| {
        if types.promised(member).is_some() {
            return true;
        }
        let member = types.expand(member);
        match types.get(member).clone() {
            Type::Array { .. } | Type::Tuple { .. } => true,
            Type::Object { properties, calls } => {
                calls.is_empty() && matches!(properties.as_slice(), [only] if only.name == ITERATOR)
            }
            Type::Intersection(parts) => parts.into_iter().any(|part| is_read_as_made(types, part)),
            _ => false,
        }
    })
}

/// The fields of `layout` that hold the property `name`: its value, or the functions of an accessor.
fn member<'l>(layout: &'l Layout, name: &str) -> impl Iterator<Item = &'l Field> {
    let names = [name.to_owned(), format!("{GETTER}{name}"), format!("{SETTER}{name}")];
    layout.fields.iter().filter(move |field| names.contains(&field.name))
}

/// A field of type `ty`; an optional one also holds `undefined` when its type says so.
fn field(types: &mut Interner, name: &str, ty: TypeId, optional: bool) -> FieldSpec {
    let repr = Repr::held(types, ty);
    let absence = match (optional, &repr) {
        (false, _) => Absence::Never,
        (true, Repr::Pointer) if !types.members(ty).contains(&well_known::UNDEFINED) => Absence::Undefined,
        (true, _) => Absence::Bit,
    };
    FieldSpec { name: name.to_owned(), repr, absence }
}

/// Whether `undefined`, what a field has at first, is a value of `ty`.
fn starts_undefined(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).iter().any(|member| matches!(types.get(*member), Type::Undefined | Type::Void | Type::Unknown))
}

/// The type of the name that the rest `rest` of an object pattern of `file` declares or assigns to.
#[must_use]
pub fn rest_type(model: &Model<'_>, file: usize, rest: &RestPat) -> Option<TypeId> {
    let Pat::Ident(name) = rest.arg.as_ref() else { return None };
    let symbol = model.declared(file, &name.id).or_else(|| model.symbol(file, &name.id))?;
    Some(model.program.symbols[symbol].ty)
}

/// The names an object literal writes, each with the accessor it is, or [`FunctionKind::Function`] for a value.
fn literal_names(model: &Model<'_>, file: usize, object: &ObjectLit) -> Vec<(String, FunctionKind)> {
    let written = object.props.iter().filter_map(|prop| match prop {
        PropOrSpread::Spread(_) => None,
        PropOrSpread::Prop(prop) => Some(match prop.as_ref() {
            Prop::Shorthand(name) => (name.sym.to_string(), FunctionKind::Function),
            Prop::Assign(assign) => (assign.key.sym.to_string(), FunctionKind::Function),
            Prop::KeyValue(kv) => (key_name(model, file, &kv.key)?, FunctionKind::Function),
            Prop::Method(m) => (key_name(model, file, &m.key)?, FunctionKind::Function),
            Prop::Getter(g) => (key_name(model, file, &g.key)?, FunctionKind::Getter),
            Prop::Setter(s) => (key_name(model, file, &s.key)?, FunctionKind::Setter),
        }),
    });
    written.collect()
}

/// The accessors of `object` that a spread after them replaces with a value.
fn replaced_accessors(
    model: &Model<'_>,
    types: &mut Interner,
    (file, object): (usize, &ObjectLit),
    env: &Env,
) -> BTreeSet<String> {
    let mut accessors = BTreeSet::new();
    let mut replaced = BTreeSet::new();
    for prop in &object.props {
        match prop {
            PropOrSpread::Prop(prop) => accessors.extend(match prop.as_ref() {
                Prop::Getter(getter) => key_name(model, file, &getter.key),
                Prop::Setter(setter) => key_name(model, file, &setter.key),
                _ => None,
            }),
            PropOrSpread::Spread(spread) => {
                let ty = model.program.type_of(file, &spread.expr).unwrap_or(well_known::ERROR);
                let ty = apply(types, ty, env);
                let copied = types.declared_properties(ty).into_iter().filter(|p| p.place != Place::Prototype);
                replaced.extend(copied.filter(|p| !p.optional && accessors.contains(&p.name)).map(|p| p.name));
            }
        }
    }
    replaced
}

/// The properties of the object that the object literal `object` of `file` makes, in the order it writes them.
#[must_use]
pub fn literal_properties(
    model: &Model<'_>,
    types: &mut Interner,
    (file, literal, object): (usize, &Expr, &ObjectLit),
    env: &Env,
) -> Vec<Property> {
    let properties = literal_type_properties(model, types, (file, literal, object), env);
    in_written_order(model, types, (file, object), env, &properties)
}

/// The properties of the object type that the object literal `object` of `file` makes a value of, in the order of the
/// type.
pub(crate) fn literal_type_properties(
    model: &Model<'_>,
    types: &mut Interner,
    (file, literal, object): (usize, &Expr, &ObjectLit),
    env: &Env,
) -> Vec<Property> {
    let written = literal_names(model, file, object);
    let units = literal_units(model, types, file, object);
    let ty = model.program.type_of(file, literal).unwrap_or(well_known::ERROR);
    let ty = apply(types, ty, env);
    let copied = inherited::copied(model, types, (file, object), env);
    let is_written = |name: &str| written.iter().any(|(own, _)| own == name);
    let chosen = chosen_member(types, ty, &written, &units).into_iter();
    chosen.filter_map(|p| inherited::of_literal(p.clone(), is_written(&p.name), &copied)).collect()
}

/// The properties that `object` writes with a literal, `done: true`, each with the type of that literal alone.
fn literal_units(model: &Model<'_>, types: &mut Interner, file: usize, object: &ObjectLit) -> Vec<(String, TypeId)> {
    let mut units = Vec::new();
    for prop in &object.props {
        let PropOrSpread::Prop(prop) = prop else { continue };
        let Prop::KeyValue(pair) = prop.as_ref() else { continue };
        let Expr::Lit(literal) = pair.value.as_ref() else { continue };
        let unit = match literal {
            Lit::Bool(value) => types.intern(Type::BooleanLiteral(value.value)),
            Lit::Str(value) => types.intern(Type::StringLiteral(value.value.to_string_lossy().into_owned())),
            Lit::Num(value) => types.intern(Type::NumberLiteral(value.value.to_bits())),
            _ => continue,
        };
        units.extend(key_name(model, file, &pair.key).map(|name| (name, unit)));
    }
    units
}

/// Whether a property of the type `ty` is only one of some literals, and `unit` is none of them.
fn is_of_others(types: &mut Interner, ty: TypeId, unit: TypeId) -> bool {
    let is_unit = |ty: &Type| matches!(ty, Type::BooleanLiteral(_) | Type::StringLiteral(_) | Type::NumberLiteral(_));
    let members = types.members(ty);
    members.iter().all(|member| *member != unit && is_unit(types.get(*member)))
}

/// The properties of a literal that writes the names `written` and is one of the object type `ty`. One given as an
/// interface whose place a class of `std/` takes has none of the members that only the class has.
fn own_properties(types: &Interner, ty: TypeId, written: &[(String, FunctionKind)]) -> Vec<Property> {
    let asked = types.asked_by_interface(ty);
    let is_own = |p: &Property| {
        let is_asked = |asked: &Vec<Property>| asked.iter().any(|q| q.name == p.name);
        asked.as_ref().is_none_or(is_asked) || written.iter().any(|(name, _)| *name == p.name)
    };
    types.declared_properties(ty).into_iter().filter(|p| !is_signature_key(&p.name) && is_own(p)).collect()
}

/// The properties of the object type among the members of `ty` that a literal writing the names `written` makes: the
/// first one that has them all and takes the literals `units`, or the first object type. The values that an index
/// signature speaks of are no property of the object.
fn chosen_member(
    types: &mut Interner,
    ty: TypeId,
    written: &[(String, FunctionKind)],
    units: &[(String, TypeId)],
) -> Vec<Property> {
    let members: Vec<TypeId> = types.members(ty).into_iter().map(|m| open(types, m)).collect();
    let objects: Vec<Vec<Property>> = members
        .into_iter()
        .filter(|m| matches!(types.get(*m), Type::Object { .. }))
        .map(|m| own_properties(types, m, written))
        .collect();
    let mut fits = |object: &Vec<Property>| {
        written.iter().all(|(n, _)| object.iter().any(|p| p.name == *n))
            && !units.iter().any(|(n, unit)| object.iter().any(|p| p.name == *n && is_of_others(types, p.ty, *unit)))
    };
    objects.iter().find(|object| fits(object)).or(objects.first()).cloned().unwrap_or_default()
}

/// A field a class declares itself.
struct OwnField {
    name: String,
    optional: bool,
    /// The type of its initializer, or of the parameter that declares it.
    value: Option<TypeId>,
}

/// The names of the fields a class declares itself.
pub(crate) fn field_names(model: &Model<'_>, class: &ClassInfo<'_>) -> Vec<String> {
    let id = model.functions[class.constructor].class;
    id.map(|id| own_fields(model, id)).unwrap_or_default().into_iter().map(|f| f.name).collect()
}

/// The names of the fields that `class` declares itself, in the order of their places, and whether each is optional.
pub(crate) fn own_field_names(model: &Model<'_>, class: ClassId) -> Vec<(String, bool)> {
    own_fields(model, class).into_iter().map(|field| (field.name, field.optional)).collect()
}

/// The name of the instance field that `member`, of a class of `file`, declares.
pub(crate) fn initialized_field(model: &Model<'_>, file: usize, member: &ClassMember) -> Option<String> {
    match member {
        ClassMember::ClassProp(p) => key_name(model, file, &p.key),
        ClassMember::PrivateProp(p) => Some(format!("#{}", p.key.name)),
        ClassMember::AutoAccessor(a) => match &a.key {
            rtc_swc::ast::Key::Private(name) => Some(format!("#{}", name.name)),
            rtc_swc::ast::Key::Public(key) => key_name(model, file, key),
        },
        _ => None,
    }
}

/// The fields `class` declares itself, in the order of its body: those a parameter of the constructor declares are
/// at the constructor.
fn own_fields(model: &Model<'_>, class: ClassId) -> Vec<OwnField> {
    let Some(info) = &model.classes[class] else { return Vec::new() };
    let type_of = |value: Option<&Expr>| value.and_then(|v| model.program.type_of(info.file, v));
    let mut out = Vec::new();
    for member in &info.ast.body {
        match member {
            ClassMember::ClassProp(p) if !p.is_static && !p.declare => {
                let Some(name) = key_name(model, info.file, &p.key) else { continue };
                out.push(OwnField { name, optional: p.is_optional, value: type_of(p.value.as_deref()) });
            }
            ClassMember::PrivateProp(p) if !p.is_static => out.push(OwnField {
                name: format!("#{}", p.key.name),
                optional: p.is_optional,
                value: type_of(p.value.as_deref()),
            }),
            ClassMember::AutoAccessor(a) if !a.is_static => {
                let name = match &a.key {
                    rtc_swc::ast::Key::Private(name) => Some(format!("#{}", name.name)),
                    rtc_swc::ast::Key::Public(key) => key_name(model, info.file, key),
                };
                let value = type_of(a.value.as_deref());
                out.extend(name.map(|name| OwnField { name, optional: false, value }));
            }
            ClassMember::Constructor(c) if c.body.is_some() => {
                let fields = c.params.iter().map(constructor_param).filter_map(|p| field_name(&p));
                out.extend(fields.map(|binding| OwnField {
                    name: binding.id.sym.to_string(),
                    optional: binding.id.optional,
                    // The parameter's own type: the instance's leaves out the one its default gives.
                    value: model.declared(info.file, &binding.id).map(|id| model.program.symbols[id].ty),
                }));
            }
            _ => {}
        }
    }
    out
}

/// Whether `class` is `Error`, the root of the error classes.
fn is_error(model: &Model<'_>, class: ClassId) -> bool {
    let info = &model.program.classes[class];
    info.base.is_none() && model.program.declares_errors(info.file)
}

/// Whether the objects of `class` have a vtable pointer: some class of its inheritance tree has an overridden
/// method, and every class of the tree has the pointer then, so that a field keeps its offset in the subclasses. Errors
/// always have it, since the runtime makes them too.
fn needs_vtable(model: &Model<'_>, class: ClassId) -> bool {
    if model.ancestry(class).last().is_some_and(|root| is_error(model, *root)) {
        return true;
    }
    let root = |c: ClassId| model.ancestry(c).last().copied();
    let tree = (0..model.classes.len()).filter(|c| root(*c) == root(class));
    tree.filter_map(|c| model.classes[c].as_ref()).any(|info| {
        info.methods
            .iter()
            .filter(|m| !m.is_static && !m.name.starts_with('#'))
            .any(|m| info.base.is_some_and(|base| model.method(base, &m.name, m.kind, false).is_some()))
    })
}
