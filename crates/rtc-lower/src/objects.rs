//! Objects: the shapes 008 gives them, their literals, and the reads and writes of their fields.
//!
//! Object types are structural, so a value of an object type is a `ptr`; the shape shows where a field is read or
//! written, through a cast. When the shapes a type admits hold the field at different places, the code asks the object
//! which shape it has.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::layout::{Absence, Field as Placed};
use rtc_analysis::model::Node;
use rtc_analysis::repr::Repr;
use rtc_analysis::shapes::is_read_as_made;
use rtc_analysis::shapes::{CLASS_FIELD, GETTER, SETTER, ShapeId, Shapes, TRACE_FIELD, literal_properties, rest_type};
use rtc_analysis::subst::apply;
use rtc_ir::{Field, Op, Type, Value};
use rtc_swc::ast::{Expr, Function, ObjectLit, Prop, PropName, RestPat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Parameter, Property, Signature, Type as Checked, TypeId, well_known};

use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::dynamic::OF_EVERY_OBJECT;
use crate::functions::Source;
use crate::integers::is_number;
use crate::shape_walk::{array_index, is_accessor};
use crate::ssa::index;

/// The shape of the objects a place of the program makes, with the properties of their type.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    pub shape: ShapeId,
    pub properties: Vec<Property>,
}

/// A place of a field: the object seen with a shape that holds it.
pub(crate) struct Slot {
    pub object: Value,
    pub field: u32,
    pub ty: Type,
    pub absence: Absence,
    /// Whether it holds a function of an accessor in place of the value.
    pub is_accessor: bool,
    pub at: At,
}

/// Where the value of a [`Slot`] is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum At {
    /// In the field.
    Field,
    /// For an object that `JSON.parse` made, at this place of `object`, the array of its values.
    Dynamic(Value),
    /// In no field: it is this length of a list.
    Length(Value),
}

/// An object under construction, with the names and the types of its fields.
pub(crate) struct Building {
    pub object: Value,
    pub fields: Vec<(String, Type)>,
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
    pub fn arguments(&self) -> Vec<TypeId> {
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

    /// The IR type of `shape` with the types that its own properties have.
    pub fn own_shape_type(&mut self, shape: ShapeId, span: Span) -> Lower<Type> {
        if let Some(known) = self.shape_types.get(&shape) {
            return Ok(known.clone());
        }
        let ty = self.shape_type(shape, &[], span)?;
        let shapes = self.shapes();
        let mut own = shapes.shapes[shape].properties.iter().map(|property| property.ty);
        // One made by a generic function has another type for other type arguments.
        let is_same = own.all(|ty| apply(&mut self.shared.types.borrow_mut(), ty, &self.env) == ty);
        if is_same && self.open_types.is_empty() {
            self.shape_types.insert(shape, ty.clone());
        }
        Ok(ty)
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
            let fits = |p: &&Property| named(p) && Repr::held(&mut self.shared.types.borrow_mut(), p.ty) == placed.repr;
            let mut of: Vec<TypeId> = properties.iter().filter(fits).map(|p| p.ty).collect();
            let own = found.properties.iter().find(named).map(|p| p.ty);
            // A function has the signature it was made with, and a list, a promise or an `Iterable` the type of its
            // values: the type that reads it may ask for another.
            let is_as_made = own.is_some_and(|ty| is_read_as_made(&mut self.shared.types.borrow_mut(), ty));
            if is_as_made || placed.repr.has_closure() {
                of.clear();
            }
            if let Some(own) = own {
                of = self.with_match(of, own);
            }
            if of.is_empty() {
                of.extend(own);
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

impl ModuleCx<'_> {
    /// How many superclasses the class of the objects of type `ty` has.
    pub fn ancestors(&self, ty: &Type) -> usize {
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
        if members.is_empty() {
            if OF_EVERY_OBJECT.contains(&name) {
                return Ok(None);
            }
            return self.named_type(receivers, span);
        }
        Ok(Some(self.cx.union(&members)))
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
        let ty = match self.exact.get(&object).copied() {
            Some(key) => self.cx.class_type(key, span)?,
            None => self.ty(object),
        };
        if let Some(key) = self.cx.class_of(&ty) {
            let shape = self.cx.shared.instances.classes[key].shape;
            let placed = shapes.shapes[shape].layout.field(name).map(|placed| (ty, placed.clone()));
            // A class has no place for an optional method that it declares and does not have.
            let absent = placed.is_none();
            return Ok((placed.into_iter().collect(), absent));
        }
        let names = [name, &format!("{accessor}{name}")];
        let (places, absent) = shapes.places(&self.cx.admitted(receivers), &names);
        let mut properties = self.cx.properties(receivers, name);
        if name == "value" && self.cx.may_be_last_step(receivers) {
            let types = &mut *self.cx.shared.types.borrow_mut();
            for property in &mut properties {
                property.ty = types.union(&[property.ty, well_known::UNDEFINED]);
            }
        }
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
        if self.may_have_length(object, (receivers, name, span)) {
            return self.per_length(object, result, &mut each, |f, each| {
                f.per_object_slot(object, (receivers, name, span), (accessor, result), each)
            });
        }
        self.per_object_slot(object, (receivers, name, span), (accessor, result), each)
    }

    /// The same for an object that is no list.
    fn per_object_slot(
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
        let has = |shape: &ShapeId, name: &str| self.cx.shapes().shapes[*shape].layout.field(name).is_some();
        let is_half = |shape: &ShapeId| has(shape, &field) && !has(shape, &format!("{wanted}{name}"));
        let is_half_literal = self.cx.admitted(receivers).iter().any(is_half);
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

    pub fn slot(&mut self, object: Value, view: &(Type, Placed)) -> Slot {
        let object = self.cast(object, &view.0);
        let field = index(self.position_of(view));
        Slot {
            object,
            field,
            ty: self.type_of_field(view),
            absence: view.1.absence,
            is_accessor: is_accessor(&view.1.name),
            at: At::Field,
        }
    }

    /// The value of the property `name` of `object`.
    pub fn read_property(&mut self, object: Value, receivers: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        let Some(ty) = self.property_type(receivers, name, span)? else {
            return match self.written_index(name).filter(|_| self.has_number_index(receivers)) {
                Some(index) => self.read_indexed(object, receivers, &index, span),
                None => self.fail(span, format!("the member `{name}`")),
            };
        };
        self.read_property_as(object, (receivers, name), (&ty, span))
    }

    /// The value of the property `name` of `object` as a `ty`, which has every type it may be of.
    pub fn read_property_as(
        &mut self,
        object: Value,
        (receivers, name): (&[TypeId], &str),
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        if let Some(index) = array_index(name).filter(|_| self.may_be_list(object, receivers)) {
            let at = self.number(f64::from(index));
            return self.when_list(
                object,
                ty,
                |f| f.list_element(object, at, ty, span),
                |f| f.read_property_as(object, (receivers, name), (ty, span)),
            );
        }
        let holders = self.holders(object, receivers, Member::method(name));
        if !holders.classes.is_empty() {
            return self.method_value((object, receivers, name), &holders, (ty, span));
        }
        let member = Member::getter(name);
        let holders = self.holders(object, receivers, member);
        self.by_class(
            object,
            &holders,
            (ty, span),
            |f, class| f.invoke(object, (class, member), &[], (ty, span)),
            |f| f.read_field(object, receivers, name, (ty, span)),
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
            let value = f.given_as(value, ty);
            let held = f.ty(value);
            let takes = |member: &Type| f.cx.fits(member, ty) || f.cx.is_match_as_texts(member, ty);
            if f.cx.members(&held).iter().any(takes) {
                f.convert(value, ty, span).map(Some)
            } else {
                // An object of another member of a union, which the test before this read leaves out.
                Ok(None)
            }
        })
    }

    /// `value`, read from a field as a `ty`. TypeScript gives the last step of a generator the type of what it returns, and
    /// the generator that a caller closed, or asks once more, returns `undefined`: a type without it throws.
    fn given_as(&mut self, value: Value, ty: &Type) -> Value {
        let has_nothing = |f: &Self, ty: &Type| f.cx.members(ty).contains(&Type::Undefined);
        let held = self.ty(value);
        let is_open = held != Type::Undefined && has_nothing(self, &held) && !has_nothing(self, ty);
        if is_open { self.taken(value, ty, true) } else { value }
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
        self.per_slot(object, (receivers, name, span), (GETTER, result), |f, slot| f.in_slot(slot, result, &each))
    }

    /// The same for an object of one of the shapes of the program.
    pub fn with_shape_field(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        result: &Type,
        each: impl Fn(&mut Self, Option<Value>) -> Lower<Option<Value>>,
    ) -> Lower<Value> {
        let of = (receivers, name, span);
        self.per_static_slot(object, of, (GETTER, result), |f, slot| f.in_slot(slot, result, &each))
    }

    /// What `each` makes of the value in `slot`, or of its absence.
    fn in_slot(
        &mut self,
        slot: Option<&Slot>,
        result: &Type,
        each: &impl Fn(&mut Self, Option<Value>) -> Lower<Option<Value>>,
    ) -> Lower<Option<Value>> {
        let Some(slot) = slot else { return each(self, None) };
        if slot.absence != Absence::Bit {
            let value = self.held_in(slot);
            return each(self, Some(value));
        }
        let (join, out) = self.join(result.clone());
        let (held, missing) = (self.body.block(), self.body.block());
        let has = self.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1);
        self.body.branch(has, held, missing);
        self.body.go_to(held);
        let value = self.load_field(slot.object, slot.field, slot.ty.clone());
        let value = each(self, Some(value))?;
        self.finish_path(join, value);
        self.body.go_to(missing);
        let value = each(self, None)?;
        self.finish_path(join, value);
        self.body.go_to(join);
        Ok(Some(out))
    }

    /// The value of the property in `slot`, which its getter gives when it has one, and is `undefined` when it has only a
    /// setter.
    pub fn held_in(&mut self, slot: &Slot) -> Value {
        match slot.at {
            At::Field => {}
            At::Dynamic(at) => return self.dynamic_value(slot, at),
            At::Length(length) => return self.whole_number(length),
        }
        self.check_set(slot);
        let held = self.load_field(slot.object, slot.field, slot.ty.clone());
        match &slot.ty {
            Type::Closure(setter) if slot.is_accessor && !setter.params.is_empty() => self.undefined(),
            Type::Closure(getter) if slot.is_accessor => {
                self.call_op(Op::CallIndirect { closure: held, args: Vec::new() }, getter.ret.clone())
            }
            _ => held,
        }
    }

    /// Throws `ERR_TDZ` when the field of `slot` is one that has no value yet.
    fn check_set(&mut self, slot: &Slot) {
        let Type::Struct(shape) = self.ty(slot.object) else { return };
        if slot.absence == Absence::Unset {
            let name = self.cx.out.shapes[shape as usize].fields[slot.field as usize].name.clone();
            let set = self.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1);
            self.check_ready(set, &name);
        }
    }

    /// `value`, written to the property `name` through a wider type, as what the object in `slot` holds there: an object
    /// of a narrower type throws for any other.
    fn checked_for(&mut self, slot: &Slot, value: Value, name: &str, span: Span) -> Lower<Value> {
        let from = self.ty(value);
        let members = self.cx.members(&from);
        let fitting = members.iter().filter(|member| self.cx.fits(member, &slot.ty)).count();
        if !matches!(slot.at, At::Field) || slot.is_accessor || fitting == members.len() {
            return Ok(value);
        }
        // A list or a promise seen through the wider type may be the one the object takes, and so may a number that
        // the object has with another type.
        let kept = self.cx.members(&slot.ty);
        let is_other = |ty: &Type| is_number(ty) && !kept.contains(ty) && kept.iter().any(is_number);
        let is_told = |f: &Self, ty: &Type| f.cx.is_list(ty) || matches!(ty, Type::Promise(_)) || is_other(ty);
        if fitting == 0 && !members.iter().any(|member| is_told(self, member)) {
            self.wrong_property(name);
            return Ok(self.never(slot.ty.clone()));
        }
        if !matches!(from, Type::Union(_)) {
            return self.member_back(value, &slot.ty, span);
        }
        self.per_member(value, &slot.ty, |f, inner, member| {
            if f.cx.fits(member, &slot.ty) && !is_other(member) {
                return f.convert(inner, &slot.ty, span).map(Some);
            }
            if is_told(f, member) {
                return f.member_back(inner, &slot.ty, span).map(Some);
            }
            f.wrong_property(name);
            Ok(None)
        })
    }

    fn write_slot(&mut self, slot: &Slot, value: Value, span: Span) -> Lower<()> {
        match slot.at {
            At::Field => {}
            At::Dynamic(at) => {
                let unknown = self.cx.unknown();
                let value = self.convert(value, &unknown, span)?;
                self.store_element(slot.object, at, value);
                return Ok(());
            }
            At::Length(_) => {
                let value = self.fitted(value, &Type::F64, span)?;
                let list = self.listed(slot.object, true);
                self.write_length(list, value);
                return Ok(());
            }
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
        let value = self.accepted(value, receivers, name, span)?;
        let member = Member::setter(name);
        let holders = self.holders(object, receivers, member);
        self.by_class(
            object,
            &holders,
            (&Type::Undefined, span),
            |f, class| f.invoke(object, (class, member), &[value], (&Type::Undefined, span)),
            |f| {
                let is_open = f.property_type(receivers, name, span)?.is_some_and(|ty| f.cx.is_unknown(&ty));
                f.per_slot(object, (receivers, name, span), (SETTER, &Type::Undefined), |f, slot| {
                    // The runtime makes the objects of the error classes, with room for their own fields (JD-046).
                    let Some(slot) = slot else {
                        f.wrong_property(name);
                        return Ok(Some(f.undefined()));
                    };
                    let value = f.fresh_as(value, &slot.ty, span)?.unwrap_or(value);
                    // A literal has no room for a property that only the one beside it has, and an object may be here
                    // because it lacks an optional property that its shape has with another type, or has `undefined`.
                    // A list or a promise is held as the object was made with it.
                    let holds_other = |ty: &Type| f.cx.is_list(ty) || matches!(ty, Type::Promise(_) | Type::Undefined);
                    let is_checked = is_open
                        || !matches!(slot.absence, Absence::Never | Absence::Unset)
                        || f.cx.members(&slot.ty).iter().any(holds_other);
                    let value = if is_checked { f.checked_for(slot, value, name, span)? } else { value };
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
        let value = self.group_as(value, ty);
        // A primitive where only objects are kept throws in `convert`.
        let refused = self.primitives_beside(&from, ty);
        let takes = |m: &Type| {
            refused.contains(m)
                || self.cx.fits(m, ty)
                || self.cx.is_match_as_texts(m, ty)
                || self.cx.is_group_as_text(&from, ty)
        };
        if !self.cx.members(&from).iter().all(takes) {
            // A literal that nothing else has yet, such as an `[]` beside a spread.
            if let Some(made) = self.fresh_as(value, ty, span)? {
                return self.convert(made, ty, span);
            }
            let (from, ty) = (self.cx.identity(&from), self.cx.identity(ty));
            return self.fail(span, format!("a write of {from} where a {ty} is kept"));
        }
        self.convert(value, ty, span)
    }

    /// Whether `object` holds the property `name`, and what `then` does with its value when it does.
    pub fn when_present(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        mut then: impl FnMut(&mut Self, Value) -> Lower<()>,
    ) -> Lower<()> {
        self.per_slot(object, (receivers, name, span), (GETTER, &Type::Undefined), |f, slot| {
            if let Some(slot) = slot {
                let own = f.own_slot(slot, (receivers, name, span))?;
                f.when_held(own.as_ref().unwrap_or(slot), span, &mut then)?;
            }
            Ok(Some(f.undefined()))
        })?;
        Ok(())
    }

    /// The `slot` of the property `name` in an object of `JSON.parse` that has it, with the type of a property that is
    /// there: no `undefined` of its absence. None for any other object, whose shape says the type.
    fn own_slot(&mut self, slot: &Slot, (receivers, name, span): (&[TypeId], &str, Span)) -> Lower<Option<Slot>> {
        let At::Dynamic(at) = slot.at else { return Ok(None) };
        let properties = self.cx.properties(receivers, name);
        let types = properties.iter().map(|p| self.cx.value_type(p.ty, span)).collect::<Lower<Vec<_>>>()?;
        let ty = self.cx.union(&types);
        Ok(Some(Slot { ty, at: At::Dynamic(at), ..*slot }))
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
        if slot.absence != Absence::Undefined {
            return Ok(value);
        }
        // `null` is a value of the field, and only `undefined` marks that it is not there.
        let ty = self.ty(value);
        let members: Vec<Type> = self.cx.members(&ty).into_iter().filter(|m| *m != Type::Undefined).collect();
        if members.is_empty() {
            return Ok(value);
        }
        let ty = self.cx.union(&members);
        self.convert(value, &ty, span)
    }

    /// What `then` does when the object holds the field of `slot`.
    pub fn when_there(&mut self, slot: &Slot, then: impl FnOnce(&mut Self) -> Lower<()>) -> Lower<()> {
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
    pub fn is_there(&mut self, slot: &Slot) -> Option<Value> {
        match slot.absence {
            Absence::Never | Absence::Unset => None,
            Absence::Bit => Some(self.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1)),
            Absence::Undefined => {
                let value = self.load_field(slot.object, slot.field, slot.ty.clone());
                Some(self.holds(value, |member| *member != Type::Undefined))
            }
        }
    }

    /// What the literal `expr` makes.
    pub fn made_by_literal(&self, expr: &Expr, literal: &ObjectLit) -> Option<Made> {
        let (file, arguments) = (self.cx.file, self.cx.arguments());
        let shape = *self.cx.shapes().literals.get(&(Node::new(file, literal.span), arguments))?;
        let types = &mut *self.cx.shared.types.borrow_mut();
        let properties = literal_properties(self.cx.shared.model, types, (file, expr, literal), &self.cx.env);
        Some(Made { shape, properties })
    }

    /// What the rest `rest` of an object pattern makes.
    pub fn made_by_rest(&self, rest: &RestPat) -> Option<Made> {
        let (file, arguments) = (self.cx.file, self.cx.arguments());
        let shape = *self.cx.shapes().rests.get(&(Node::new(file, rest.span), arguments))?;
        let ty = self.cx.concrete(rest_type(self.cx.shared.model, file, rest)?);
        Some(Made { shape, properties: self.cx.shared.types.borrow().declared_properties(ty) })
    }

    /// A new object of the shape `made`, which the literal, the pattern or the call at `span` makes. A field that marks its absence with
    /// `undefined` starts with it, since the zeroed memory of the allocation means `null`.
    pub fn build(&mut self, made: Option<Made>, (kind, span): (AllocationKind, Span)) -> Lower<Building> {
        let region = self.cx.region_of(kind, span)?;
        self.build_in(made, region, span)
    }

    /// The same in `region`.
    pub fn build_in(
        &mut self,
        made: Option<Made>,
        region: rtc_analysis::escape::Region,
        span: Span,
    ) -> Lower<Building> {
        let Some(made) = made else { return self.fail(span, "an object without a shape") };
        let ty = self.cx.shape_type(made.shape, &made.properties, span)?;
        let object = self.alloc(ty.clone(), region);
        let Type::Struct(shape) = ty else { return self.fail(span, "an object without a shape") };
        let absences = self.cx.absences(made.shape);
        self.start_fields(object, &absences, |_| false, span)?;
        let fields = self.cx.out.shapes[shape as usize].fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect();
        Ok(Building { object, fields, properties: made.properties })
    }

    pub fn put(&mut self, building: &Building, name: &str, value: Value, span: Span) -> Lower<()> {
        let Some(position) = building.fields.iter().position(|(n, ..)| n == name) else {
            return self.fail(span, format!("the field `{name}`"));
        };
        let ty = &building.fields[position].1;
        let value = self.fresh_as(value, ty, span)?.unwrap_or(value);
        let value = self.fitted(value, ty, span)?;
        self.store_field(building.object, index(position), value);
        Ok(())
    }

    pub fn property(&mut self, building: &Building, prop: &Prop) -> Lower<()> {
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
