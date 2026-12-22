//! Objects: the shapes 008 gives them, their literals, and the reads and writes of their fields.
//!
//! Object types are structural, so a value of an object type is a `ptr`; the shape shows where a field is read or
//! written, through a cast. When the shapes a type admits hold the field at different places, the code asks the object
//! which shape it has.

use std::collections::BTreeSet;

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::layout::{Absence, Field as Placed};
use rtc_analysis::model::Node;
use rtc_analysis::repr::Repr;
use rtc_analysis::shapes::{CLASS_FIELD, GETTER, SETTER, ShapeId, Shapes, TRACE_FIELD, literal_properties, rest_type};
use rtc_ir::inst::BinaryOp;
use rtc_ir::{Field, Op, Type, Value};
use rtc_swc::ast::{Expr, Function, ObjectLit, Prop, PropName, PropOrSpread, RestPat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Parameter, Place, Property, Signature, Type as Checked, TypeId, well_known};

use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::Source;
use crate::ssa::index;

/// The shape of the objects a place of the program makes, with the properties of their type.
#[derive(Clone, Debug)]
struct Made {
    shape: ShapeId,
    properties: Vec<Property>,
}

/// A place of a field: the object seen with a shape that holds it.
pub(crate) struct Slot {
    pub object: Value,
    pub field: u32,
    pub ty: Type,
    pub absence: Absence,
    /// Whether it holds a function of an accessor in place of the value.
    pub is_accessor: bool,
    /// For an object that `JSON.parse` made, the place of the value in `object`, the array of its values.
    pub at: Option<Value>,
}

/// An object under construction, with the names and the types of its fields.
struct Building {
    object: Value,
    fields: Vec<(String, Type)>,
    properties: Vec<Property>,
}

impl<'a> ModuleCx<'a> {
    /// The shapes of the objects of the program.
    pub fn shapes(&self) -> &'a Shapes {
        &self.shared.analysis.shapes
    }

    /// How each field of `shape` says that it is absent.
    pub fn absences(&self, shape: ShapeId) -> Vec<Absence> {
        self.shapes().shapes[shape].layout.fields.iter().map(|f| f.absence).collect()
    }

    /// The type arguments in force, as the analysis keys what they change.
    fn arguments(&self) -> Vec<TypeId> {
        self.env.iter().map(|(_, ty)| *ty).collect()
    }

    /// The type of the field `placed`, whose property has one of the types `of`: `undefined` marks the absence of a
    /// field that holds a pointer.
    fn field_type(&mut self, placed: &Placed, of: &[TypeId], span: Span) -> Lower<Type> {
        let mut members = of.iter().map(|ty| self.value_type(*ty, span)).collect::<Lower<Vec<_>>>()?;
        if placed.absence == Absence::Undefined {
            members.push(Type::Undefined);
        }
        Ok(self.union(&members))
    }

    /// The IR type of `shape`, whose fields have the types that `properties` gives, or else its own.
    pub fn shape_type(&mut self, shape: ShapeId, properties: &[Property], span: Span) -> Lower<Type> {
        if let Some(key) = self.shared.instances.of_shape(shape) {
            return self.class_type(key, span);
        }
        let fields = self.fields(shape, properties, span)?;
        Ok(self.shape(&format!("@object.{shape}"), fields))
    }

    /// The fields of `shape`, with the types that `properties` gives, or else its own.
    pub fn fields(&mut self, shape: ShapeId, properties: &[Property], span: Span) -> Lower<Vec<Field>> {
        let found = &self.shapes().shapes[shape];
        let mut fields = Vec::new();
        for placed in &found.layout.fields {
            if placed.name.starts_with(CLASS_FIELD) || placed.name == TRACE_FIELD {
                fields.push(Field { name: placed.name.clone(), ty: Type::Ptr, optional: false });
                continue;
            }
            if let Some(ty) = self.accessor_type(placed, &found.properties, span)? {
                fields.push(Field { name: placed.name.clone(), ty, optional: false });
                continue;
            }
            let named = |p: &&Property| p.name == placed.name;
            let fits = |p: &&Property| named(p) && Repr::of(&self.shared.types.borrow(), p.ty) == placed.repr;
            let mut of: Vec<TypeId> = properties.iter().filter(fits).map(|p| p.ty).collect();
            if placed.repr.has_closure() {
                // The function has the signature it was made with, and the type that reads it may ask for another.
                of.clear();
            }
            if of.is_empty() {
                of.extend(found.properties.iter().find(named).map(|p| p.ty));
            }
            let ty = self.field_type(placed, &of, span)?;
            fields.push(Field { name: placed.name.clone(), ty, optional: placed.presence.is_some() });
        }
        Ok(fields)
    }

    /// The type of the field `placed` when it holds the getter or the setter of one of `properties`.
    fn accessor_type(&mut self, placed: &Placed, properties: &[Property], span: Span) -> Lower<Option<Type>> {
        let (name, is_getter) = match (placed.name.strip_prefix(GETTER), placed.name.strip_prefix(SETTER)) {
            (Some(name), _) => (name, true),
            (_, Some(name)) => (name, false),
            _ => return Ok(None),
        };
        let Some(property) = properties.iter().find(|p| p.name == name) else { return Ok(None) };
        let ty = self.accessor(property.ty, is_getter);
        Ok(Some(Type::Closure(Box::new(self.signature_of(ty, span)?))))
    }

    /// The checker's type of the getter, or the setter, of a property of type `ty`.
    fn accessor(&self, ty: TypeId, is_getter: bool) -> TypeId {
        let value = Parameter { name: "value".to_owned(), ty, optional: false, rest: false };
        let signature =
            if is_getter { Signature::new(Vec::new(), ty) } else { Signature::new(vec![value], well_known::VOID) };
        let accessor = Checked::Object { properties: Vec::new(), calls: vec![signature] };
        self.shared.types.borrow_mut().intern(accessor)
    }
}

/// Those of `fields`, which are in declaration order, that `Object.keys` gives, in its order: the indices of an array by
/// number, then the rest. A private name is not a property, nor is what the compiler adds. The two functions of an
/// accessor are one property, whose getter stands for it if there is one.
fn enumerable(fields: &[Placed]) -> Vec<&Placed> {
    let is_added = |name: &str| name.starts_with(CLASS_FIELD) || name == TRACE_FIELD || name.starts_with('#');
    let mut seen = BTreeSet::new();
    let named = fields.iter().filter(|f| !is_added(&f.name) && seen.insert(property_name(&f.name)));
    let getter =
        |field: &Placed| fields.iter().find(|f| f.name.strip_prefix(GETTER) == Some(property_name(&field.name)));
    let named = named.map(|field| getter(field).unwrap_or(field));
    let (mut indices, others): (Vec<&Placed>, Vec<&Placed>) =
        named.partition(|f| array_index(property_name(&f.name)).is_some());
    indices.sort_by_key(|field| array_index(property_name(&field.name)));
    indices.into_iter().chain(others).collect()
}

/// Whether the field `name` holds a function of an accessor.
fn is_accessor(name: &str) -> bool {
    name.starts_with(GETTER) || name.starts_with(SETTER)
}

/// The name of the property whose value, or one of whose accessors, the field `name` holds.
fn property_name(name: &str) -> &str {
    name.strip_prefix(GETTER).or_else(|| name.strip_prefix(SETTER)).unwrap_or(name)
}

/// The index of an array that `name` is.
fn array_index(name: &str) -> Option<u32> {
    name.parse::<u32>().ok().filter(|index| *index != u32::MAX && index.to_string() == name)
}

impl ModuleCx<'_> {
    /// How many superclasses the class of the objects of type `ty` has.
    fn ancestors(&self, ty: &Type) -> usize {
        let Type::Struct(shape) = ty else { return 0 };
        let above = |shape: &u32| self.out.shapes[*shape as usize].extends;
        std::iter::successors(above(shape), above).count()
    }

    /// Whether one of `views` is a superclass of the class of `shape`.
    fn is_seen(&self, shape: u32, views: &[(Type, Placed)]) -> bool {
        let above = |shape: &u32| self.out.shapes[*shape as usize].extends;
        std::iter::successors(above(&shape), above).any(|s| views.iter().any(|view| view.0 == Type::Struct(s)))
    }
}

impl FunctionCx<'_, '_> {
    /// A value of type `ty` in code no value reaches.
    pub fn never(&mut self, ty: Type) -> Value {
        let is_dead = self.body.is_dead();
        self.body.end(Op::Unreachable);
        let (block, value) = self.join(ty);
        self.body.go_to(block);
        if is_dead {
            self.body.kill();
        }
        value
    }

    /// The type a read of `name` gives: `undefined` too when it may be absent. None when the types have no such
    /// property.
    pub fn property_type(&mut self, receivers: &[TypeId], name: &str, span: Span) -> Lower<Option<Type>> {
        let properties = self.cx.properties(receivers, name);
        let mut members = properties.iter().map(|p| self.cx.value_type(p.ty, span)).collect::<Lower<Vec<_>>>()?;
        if properties.iter().any(|p| p.optional) {
            members.push(Type::Undefined);
        }
        Ok(if members.is_empty() { None } else { Some(self.cx.union(&members)) })
    }

    /// The views of `object`, of one of the types `receivers`, through which its property `name` is reached, each with
    /// its place, which may hold the function `accessor` names; and whether some object it may be does not have it.
    fn places_of(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        accessor: &str,
    ) -> Lower<(Vec<(Type, Placed)>, bool)> {
        let shapes = self.cx.shapes();
        let ty = self.ty(object);
        if let Some(key) = self.cx.class_of(&ty) {
            let shape = self.cx.shared.instances.classes[key].shape;
            let placed = shapes.shapes[shape].layout.field(name).map(|placed| (ty, placed.clone()));
            return Ok((placed.into_iter().collect(), false));
        }
        let names = [name, &format!("{accessor}{name}")];
        let (places, absent) = shapes.places(&self.cx.shared.types.borrow(), receivers, &names);
        let properties = self.cx.properties(receivers, name);
        let mut views = Vec::new();
        for (shape, placed) in places {
            views.push((self.cx.shape_type(shape, &properties, span)?, placed));
        }
        Ok((views, absent))
    }

    /// Lowers `each` for the place where `object`, of one of the types `receivers`, holds `name`, and joins the
    /// results, of type `result`; it gets no place for an object without the field, and gives none for one the value
    /// cannot be.
    fn per_slot(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        (accessor, result): (&str, &Type),
        mut each: impl FnMut(&mut Self, Option<&Slot>) -> Lower<Option<Value>>,
    ) -> Lower<Value> {
        if self.may_be_dynamic(object, receivers) {
            return self.per_kind_of_object(object, (receivers, name, span), result, &mut each, |f, each| {
                f.per_static_slot(object, (receivers, name, span), (accessor, result), each)
            });
        }
        self.per_static_slot(object, (receivers, name, span), (accessor, result), each)
    }

    /// The same for an object of one of the shapes of the program.
    fn per_static_slot(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        (accessor, result): (&str, &Type),
        mut each: impl FnMut(&mut Self, Option<&Slot>) -> Lower<Option<Value>>,
    ) -> Lower<Value> {
        let (views, absent) = self.places_of(object, (receivers, name, span), accessor)?;
        let Some((first, others)) = views.split_first() else {
            // Either no object of these types has the field, or the program makes none of them.
            let value = if absent { each(self, None)? } else { None };
            if value.is_none() {
                self.refuse_side(object, (receivers, name), accessor);
            }
            return Ok(value.unwrap_or_else(|| self.never(result.clone())));
        };
        let first_type = self.type_of_field(first);
        if !absent && others.iter().all(|v| v.1 == first.1 && self.type_of_field(v) == first_type) {
            let slot = self.slot(object, first);
            let value = each(self, Some(&slot))?;
            return Ok(value.unwrap_or_else(|| self.never(result.clone())));
        }
        let (join, out) = self.join(result.clone());
        for (at, view) in views.iter().enumerate() {
            let Type::Struct(shape) = view.0 else { continue };
            // The objects of a class are those of its superclass too, which has the field at the same place.
            if self.cx.is_seen(shape, &views[..at]) {
                continue;
            }
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let slot = self.slot(object, view);
            let value = each(self, Some(&slot))?;
            self.finish_path(join, value);
            self.body.go_to(next);
        }
        let value = if absent { each(self, None)? } else { None };
        if value.is_none() {
            self.refuse_side(object, (receivers, name), accessor);
        }
        self.finish_path(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// Throws when `object` may have the property `name` without the side of the accessor that `wanted` names: TypeScript
    /// accepts a read of a property that has only a setter, and a write of one with only a getter through another type.
    fn refuse_side(&mut self, object: Value, (receivers, name): (&[TypeId], &str), wanted: &str) {
        let (member, other, field) = match wanted {
            GETTER => (Member::getter(name), Member::setter(name), format!("{SETTER}{name}")),
            _ => (Member::setter(name), Member::getter(name), format!("{GETTER}{name}")),
        };
        let classes = self.holders(object, receivers, other).classes;
        let is_half_class = classes.into_iter().any(|class| self.cx.owner(class, member).is_none());
        let types = self.cx.shared.types.borrow();
        let has = |shape: &ShapeId, name: &str| self.cx.shapes().shapes[*shape].layout.field(name).is_some();
        let is_half = |shape: &ShapeId| has(shape, &field) && !has(shape, &format!("{wanted}{name}"));
        let is_half_literal = self.cx.shapes().admitted(&types, receivers).iter().any(is_half);
        drop(types);
        if is_half_class || is_half_literal {
            self.wrong_property(name);
        }
    }

    pub fn finish_path(&mut self, join: rtc_ir::BlockId, value: Option<Value>) {
        match value {
            Some(value) => self.body.jump_with(join, value),
            None => self.body.end(Op::Unreachable),
        }
    }

    fn position_of(&self, view: &(Type, Placed)) -> usize {
        let Type::Struct(shape) = view.0 else { return 0 };
        self.cx.out.shapes[shape as usize].fields.iter().position(|f| f.name == view.1.name).unwrap_or_default()
    }

    fn type_of_field(&self, view: &(Type, Placed)) -> Type {
        let Type::Struct(shape) = view.0 else { return Type::Ptr };
        self.cx.out.shapes[shape as usize].fields[self.position_of(view)].ty.clone()
    }

    fn slot(&mut self, object: Value, view: &(Type, Placed)) -> Slot {
        let object = self.cast(object, &view.0);
        let field = index(self.position_of(view));
        Slot {
            object,
            field,
            ty: self.type_of_field(view),
            absence: view.1.absence,
            is_accessor: is_accessor(&view.1.name),
            at: None,
        }
    }

    /// The value of the property `name` of `object`.
    pub fn read_property(&mut self, object: Value, receivers: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        let Some(ty) = self.property_type(receivers, name, span)? else {
            return self.fail(span, format!("the member `{name}`"));
        };
        let holders = self.holders(object, receivers, Member::method(name));
        if !holders.classes.is_empty() {
            return self.method_value((object, receivers, name), &holders, (&ty, span));
        }
        let member = Member::getter(name);
        let holders = self.holders(object, receivers, member);
        self.by_class(
            object,
            &holders,
            (&ty, span),
            |f, class| f.invoke(object, (class, member), &[], (&ty, span)),
            |f| f.read_field(object, receivers, name, (&ty, span)),
        )
    }

    /// The value of the field `name` of `object`, as a `ty`.
    pub fn read_field(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        name: &str,
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        self.with_field(object, (receivers, name, span), ty, |f, value| {
            let Some(value) = value else { return f.absent(ty, span) };
            let held = f.ty(value);
            if f.cx.members(&held).iter().any(|member| f.cx.fits(member, ty)) {
                f.convert(value, ty, span).map(Some)
            } else {
                // An object of another member of a union, which the test before this read leaves out.
                Ok(None)
            }
        })
    }

    /// What `each` makes, of type `result`, of the value in the field `name` of `object`, which it gets with the type the
    /// field has, or of its absence. It gives none for what cannot be.
    pub fn with_field(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        result: &Type,
        each: impl Fn(&mut Self, Option<Value>) -> Lower<Option<Value>>,
    ) -> Lower<Value> {
        self.per_slot(object, (receivers, name, span), (GETTER, result), |f, slot| {
            let Some(slot) = slot else { return each(f, None) };
            if slot.absence != Absence::Bit {
                let value = f.held_in(slot);
                return each(f, Some(value));
            }
            let (join, out) = f.join(result.clone());
            let (held, missing) = (f.body.block(), f.body.block());
            let has = f.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1);
            f.body.branch(has, held, missing);
            f.body.go_to(held);
            let value = f.load_field(slot.object, slot.field, slot.ty.clone());
            let value = each(f, Some(value))?;
            f.finish_path(join, value);
            f.body.go_to(missing);
            let value = each(f, None)?;
            f.finish_path(join, value);
            f.body.go_to(join);
            Ok(Some(out))
        })
    }

    /// The value of the property in `slot`, which its getter gives when it has one, and is `undefined` when it has only a
    /// setter.
    fn held_in(&mut self, slot: &Slot) -> Value {
        if let Some(at) = slot.at {
            return self.dynamic_value(slot, at);
        }
        let held = self.load_field(slot.object, slot.field, slot.ty.clone());
        match &slot.ty {
            Type::Closure(setter) if slot.is_accessor && !setter.params.is_empty() => self.undefined(),
            Type::Closure(getter) if slot.is_accessor => {
                self.call_op(Op::CallIndirect { closure: held, args: Vec::new() }, getter.ret.clone())
            }
            _ => held,
        }
    }

    fn write_slot(&mut self, slot: &Slot, value: Value, span: Span) -> Lower<()> {
        if let Some(at) = slot.at {
            let unknown = self.cx.unknown();
            let value = self.convert(value, &unknown, span)?;
            self.store_element(slot.object, at, value);
            return Ok(());
        }
        match &slot.ty {
            Type::Closure(setter) if slot.is_accessor => {
                let args = self.passed(&[value], &setter.params, span)?;
                let closure = self.load_field(slot.object, slot.field, slot.ty.clone());
                self.call_op(Op::CallIndirect { closure, args }, setter.ret.clone());
            }
            ty => {
                let value = self.fitted(value, ty, span)?;
                self.store_field(slot.object, slot.field, value);
            }
        }
        Ok(())
    }

    /// `undefined` as a `result`, or none if it cannot be one.
    pub fn absent(&mut self, result: &Type, span: Span) -> Lower<Option<Value>> {
        if !self.cx.members(result).contains(&Type::Undefined) {
            return Ok(None);
        }
        let undefined = self.undefined();
        self.convert(undefined, result, span).map(Some)
    }

    /// Stores `value` in the property `name` of `object`.
    pub fn write_property(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        name: &str,
        value: Value,
        span: Span,
    ) -> Lower<()> {
        let member = Member::setter(name);
        let holders = self.holders(object, receivers, member);
        self.by_class(
            object,
            &holders,
            (&Type::Undefined, span),
            |f, class| f.invoke(object, (class, member), &[value], (&Type::Undefined, span)),
            |f| {
                f.per_slot(object, (receivers, name, span), (SETTER, &Type::Undefined), |f, slot| {
                    let Some(slot) = slot else { return Ok(None) };
                    f.write_slot(slot, value, span)?;
                    Ok(Some(f.undefined()))
                })
            },
        )?;
        Ok(())
    }

    /// Stores `undefined` in the fields of a new `object` that hold it, since the zeroed memory of the allocation means
    /// `null`: those that mark their absence with it, and among those that `starts` accepts the ones whose type has it.
    pub fn start_fields(
        &mut self,
        object: Value,
        absences: &[Absence],
        starts: impl Fn(Absence) -> bool,
        span: Span,
    ) -> Lower<()> {
        let Type::Struct(shape) = self.ty(object) else { return Ok(()) };
        for (position, absence) in absences.iter().enumerate() {
            let ty = self.cx.out.shapes[shape as usize].fields[position].ty.clone();
            if *absence == Absence::Undefined || (starts(*absence) && self.cx.members(&ty).contains(&Type::Undefined)) {
                let undefined = self.undefined();
                let value = self.convert(undefined, &ty, span)?;
                self.store_field(object, index(position), value);
            }
        }
        Ok(())
    }

    /// `value` as a `ty` that holds everything it can be: a wider type sees the same object in TypeScript, and a field
    /// or an element of the narrower one has no room for the rest.
    pub fn fitted(&mut self, value: Value, ty: &Type, span: Span) -> Lower<Value> {
        let from = self.ty(value);
        if self.cx.members(&from).iter().any(|m| !self.cx.fits(m, ty)) {
            return self.fail(span, format!("a write of {from} where a {ty} is kept"));
        }
        self.convert(value, ty, span)
    }

    /// Whether `object` holds the property `name`, and what `then` does with its value when it does.
    fn when_present(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        mut then: impl FnMut(&mut Self, Value) -> Lower<()>,
    ) -> Lower<()> {
        self.per_slot(object, (receivers, name, span), (GETTER, &Type::Undefined), |f, slot| {
            if let Some(slot) = slot {
                f.when_held(slot, span, &mut then)?;
            }
            Ok(Some(f.undefined()))
        })?;
        Ok(())
    }

    /// What `then` does with the value in `slot`, when the object holds the field.
    fn when_held(&mut self, slot: &Slot, span: Span, mut then: impl FnMut(&mut Self, Value) -> Lower<()>) -> Lower<()> {
        self.when_there(slot, |f| {
            let value = f.present_in(slot, span)?;
            then(f, value)
        })
    }

    /// The value in `slot` where the object is known to hold the field.
    pub fn present_in(&mut self, slot: &Slot, span: Span) -> Lower<Value> {
        let value = self.held_in(slot);
        if slot.absence == Absence::Undefined { self.present(value, span) } else { Ok(value) }
    }

    /// What `then` does when the object holds the field of `slot`.
    fn when_there(&mut self, slot: &Slot, then: impl FnOnce(&mut Self) -> Lower<()>) -> Lower<()> {
        let Some(has) = self.is_there(slot) else { return then(self) };
        let (held, next) = (self.body.block(), self.body.block());
        self.body.branch(has, held, next);
        self.body.go_to(held);
        then(self)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Whether the object holds the field of `slot`; none when every one does.
    fn is_there(&mut self, slot: &Slot) -> Option<Value> {
        match slot.absence {
            Absence::Never => None,
            Absence::Bit => Some(self.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1)),
            Absence::Undefined => {
                let value = self.load_field(slot.object, slot.field, slot.ty.clone());
                Some(self.holds(value, |member| *member != Type::Undefined))
            }
        }
    }

    /// Lowers `then` for each enumerable property that `object`, of one of the types `receivers`, holds, with its name
    /// and its place, in the order of ECMAScript.
    pub fn each_property(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        span: Span,
        mut then: impl FnMut(&mut Self, &str, &Slot) -> Lower<()>,
    ) -> Lower<()> {
        let next = self.body.block();
        self.per_shape(object, receivers, span, |f, ty, id| {
            let layout = &f.cx.shapes().shapes[id].layout;
            for placed in enumerable(&layout.fields) {
                let slot = f.slot(object, &(ty.clone(), placed.clone()));
                f.when_there(&slot, |f| then(f, property_name(&placed.name), &slot))?;
            }
            f.body.jump(next);
            Ok(())
        })?;
        // An `unknown` that `typeof` says is an object may be one of no shape: a list, a promise.
        self.wrong_property("");
        self.body.go_to(next);
        Ok(())
    }

    /// Lowers `each` for each shape that `object`, of one of the types `receivers`, may have, where it has it, with the
    /// type of the shape. The code goes on for an object of none of them, so `each` leaves its block.
    fn per_shape(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        span: Span,
        mut each: impl FnMut(&mut Self, &Type, ShapeId) -> Lower<()>,
    ) -> Lower<()> {
        let shapes = self.cx.shapes().admitted(&self.cx.shared.types.borrow(), receivers);
        let mut views = Vec::new();
        for shape in shapes {
            views.push((self.cx.shape_type(shape, &[], span)?, shape));
        }
        // An object of a class is one of its superclass too, so the class asks first.
        views.sort_by_key(|(ty, _)| std::cmp::Reverse(self.cx.ancestors(ty)));
        for (ty, id) in views {
            let Type::Struct(shape) = ty else { continue };
            let (yes, other) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, yes, other);
            self.body.go_to(yes);
            each(self, &ty, id)?;
            self.body.go_to(other);
        }
        Ok(())
    }

    /// Whether `object`, of one of the types `receivers`, has a property that `is_named` accepts, its methods included,
    /// in `join`; the code goes on for an object of no shape of the program.
    pub fn property_in_shapes(
        &mut self,
        object: Value,
        (receivers, span): (&[TypeId], Span),
        join: rtc_ir::BlockId,
        mut is_named: impl FnMut(&mut Self, &str) -> Option<Value>,
    ) -> Lower<()> {
        self.per_shape(object, receivers, span, |f, ty, id| {
            let shape = &f.cx.shapes().shapes[id];
            let mut found = f.boolean(false);
            for property in shape.properties.iter().filter(|p| !p.name.starts_with('#')) {
                let Some(named) = is_named(f, &property.name) else { continue };
                let field = shape.layout.fields.iter().find(|field| property_name(&field.name) == property.name);
                let slot = field.map(|field| f.slot(object, &(ty.clone(), field.clone())));
                let there = slot.and_then(|slot| f.is_there(&slot));
                let has = there.map_or(named, |there| f.binary(BinaryOp::Band, named, there, Type::I1));
                found = f.binary(BinaryOp::Bor, found, has, Type::I1);
            }
            f.body.jump_with(join, found);
            Ok(())
        })
    }

    /// What the literal `expr` makes.
    fn made_by_literal(&self, expr: &Expr, literal: &ObjectLit) -> Option<Made> {
        let (file, arguments) = (self.cx.file, self.cx.arguments());
        let shape = *self.cx.shapes().literals.get(&(Node::new(file, literal.span), arguments))?;
        let types = &mut *self.cx.shared.types.borrow_mut();
        let properties = literal_properties(self.cx.shared.model, types, (file, expr, literal), &self.cx.env);
        Some(Made { shape, properties })
    }

    /// What the rest `rest` of an object pattern makes.
    fn made_by_rest(&self, rest: &RestPat) -> Option<Made> {
        let (file, arguments) = (self.cx.file, self.cx.arguments());
        let shape = *self.cx.shapes().rests.get(&(Node::new(file, rest.span), arguments))?;
        let ty = self.cx.concrete(rest_type(self.cx.shared.model, file, rest)?);
        Some(Made { shape, properties: self.cx.shared.types.borrow().declared_properties(ty) })
    }

    /// A new object of the shape `made`, which the literal or the pattern at `span` makes. A field that marks its absence with
    /// `undefined` starts with it, since the zeroed memory of the allocation means `null`.
    fn build(&mut self, made: Option<Made>, span: Span) -> Lower<Building> {
        let Some(made) = made else { return self.fail(span, "an object without a shape") };
        let ty = self.cx.shape_type(made.shape, &made.properties, span)?;
        let region = self.cx.region_of(AllocationKind::Object, span)?;
        let object = self.alloc(ty.clone(), region);
        let Type::Struct(shape) = ty else { return self.fail(span, "an object without a shape") };
        let absences = self.cx.absences(made.shape);
        self.start_fields(object, &absences, |_| false, span)?;
        let fields = self.cx.out.shapes[shape as usize].fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
        Ok(Building { object, fields, properties: made.properties })
    }

    fn put(&mut self, building: &Building, name: &str, value: Value, span: Span) -> Lower<()> {
        let Some(position) = building.fields.iter().position(|(n, ..)| n == name) else {
            return self.fail(span, format!("the field `{name}`"));
        };
        let value = self.fitted(value, &building.fields[position].1, span)?;
        self.store_field(building.object, index(position), value);
        Ok(())
    }

    /// Copies to the object the fields it has in common with `source`.
    fn copy(&mut self, building: &Building, source: Value, receivers: &[TypeId], span: Span) -> Lower<()> {
        for (name, ..) in &building.fields {
            let properties = self.cx.properties(receivers, name);
            if !properties.is_empty() && properties.iter().all(|p| p.place == Place::SetOnly) {
                let undefined = self.undefined();
                self.put(building, name, undefined, span)?;
                continue;
            }
            // A method is not a field of its object, so there is nothing to copy.
            if properties.is_empty()
                || self
                    .cx
                    .shapes()
                    .places(&self.cx.shared.types.borrow(), receivers, &[name, &format!("{GETTER}{name}")])
                    .0
                    .is_empty()
            {
                continue;
            }
            self.when_present(source, (receivers, name, span), |f, value| f.put(building, name, value, span))?;
        }
        Ok(())
    }

    /// What the rest of an object pattern gives: a new object with the fields the pattern does not name.
    pub fn object_rest(&mut self, source: Value, receivers: &[TypeId], rest: &RestPat) -> Lower<Value> {
        let building = self.build(self.made_by_rest(rest), rest.span)?;
        self.copy(&building, source, receivers, rest.span)?;
        Ok(self.cast(building.object, &Type::Ptr))
    }

    pub fn object_literal(&mut self, expr: &Expr, literal: &ObjectLit) -> Lower<Value> {
        let building = self.build(self.made_by_literal(expr, literal), literal.span)?;
        for (position, prop) in literal.props.iter().enumerate() {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let receivers = [self.checked(&spread.expr)?];
                    let source = self.expr(&spread.expr)?;
                    if self.ty(source) != Type::Ptr {
                        return self.fail(spread.expr.span(), "a spread of a value that is not always an object");
                    }
                    if self.may_replace_accessor(&literal.props[..position], &receivers)? {
                        return self.fail(spread.expr.span(), "a spread that may replace an accessor");
                    }
                    self.copy(&building, source, &receivers, spread.expr.span())?;
                }
                PropOrSpread::Prop(prop) => self.property(&building, prop)?,
            }
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// Whether an object of one of the types `receivers` has an optional property that one of `before` is an accessor of.
    fn may_replace_accessor(&mut self, before: &[PropOrSpread], receivers: &[TypeId]) -> Lower<bool> {
        for prop in before {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let key = match prop.as_ref() {
                Prop::Getter(getter) => &getter.key,
                Prop::Setter(setter) => &setter.key,
                _ => continue,
            };
            let name = self.key_of(key)?;
            if self.cx.properties(receivers, &name).iter().any(|p| p.optional) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn property(&mut self, building: &Building, prop: &Prop) -> Lower<()> {
        let span = prop.span();
        let (name, value) = match prop {
            Prop::Shorthand(ident) => {
                let expr = Expr::Ident(ident.clone());
                (ident.sym.to_string(), self.expr(&expr)?)
            }
            Prop::KeyValue(pair) => {
                let name = self.key_of(&pair.key)?;
                (name, self.expr(&pair.value)?)
            }
            Prop::Method(method) => {
                let name = self.key_of(&method.key)?;
                let Some(source) = Source::function(&method.function) else {
                    return self.fail(span, "a method without a body");
                };
                let ty = building.properties.iter().find(|p| p.name == name).map(|p| self.cx.concrete(p.ty));
                let Some(ty) = ty.and_then(|ty| self.cx.callable(ty)) else {
                    return self.fail(span, "a method without a type");
                };
                (name.clone(), self.closure(&format!("{}.{name}", self.name), &source, ty)?)
            }
            Prop::Getter(getter) => return self.accessor_property(building, (&getter.key, &getter.function), GETTER),
            Prop::Setter(setter) => return self.accessor_property(building, (&setter.key, &setter.function), SETTER),
            Prop::Assign(_) => return self.fail(span, "a default outside a pattern"),
        };
        self.put(building, &name, value, span)
    }

    /// Puts in the new object the function `function` of an accessor, whose field starts with `prefix`.
    fn accessor_property(
        &mut self,
        building: &Building,
        (key, function): (&PropName, &Function),
        prefix: &str,
    ) -> Lower<()> {
        let name = self.key_of(key)?;
        if building.fields.iter().any(|(field, _)| *field == name) {
            // A spread after it gives the property a value.
            return Ok(());
        }
        let property = building.properties.iter().find(|p| p.name == name).map(|p| self.cx.concrete(p.ty));
        let (Some(property), Some(source)) = (property, Source::function(function)) else {
            return self.fail(function.span, "an accessor without a type");
        };
        let ty = self.cx.accessor(property, prefix == GETTER);
        let value = self.closure(&format!("{}.{prefix}{name}", self.name), &source, ty)?;
        self.put(building, &format!("{prefix}{name}"), value, function.span)
    }
}
