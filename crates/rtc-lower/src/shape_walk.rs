//! What code does for each shape that an object may have, and for each property of a shape.

use std::collections::BTreeSet;
use std::sync::Arc;

use rtc_analysis::compat::{Fits, admits, may_be_library};
use rtc_analysis::layout::Field as Placed;
use rtc_analysis::model::{ClassId, key_name};
use rtc_analysis::shapes::{CLASS_FIELD, GETTER, SETTER, ShapeId, TRACE_FIELD};
use rtc_ir::inst::BinaryOp;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::ClassMember;
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::body::to;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::instances::ClassKey;
use crate::objects::Slot;

/// The own properties among `fields`, which are in declaration order, in the order of ECMAScript: the indices of an array
/// by number, then the rest. A private name is not a property, nor is what the compiler adds. The two functions of an
/// accessor are one property, whose getter stands for it if there is one.
fn own(fields: &[Placed]) -> Vec<&Placed> {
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
pub(crate) fn is_accessor(name: &str) -> bool {
    name.starts_with(GETTER) || name.starts_with(SETTER)
}

/// The name of the property whose value, or one of whose accessors, the field `name` holds.
pub(crate) fn property_name(name: &str) -> &str {
    name.strip_prefix(GETTER).or_else(|| name.strip_prefix(SETTER)).unwrap_or(name)
}

/// The index of an array that `name` is.
pub(crate) fn array_index(name: &str) -> Option<u32> {
    name.parse::<u32>().ok().filter(|index| *index != u32::MAX && index.to_string() == name)
}

/// The most shapes that the code asks an object about one by one. With more of them it asks once for the place of its shape
/// in a table: a test is a comparison, and the table is a read of memory and a jump that is not known.
const ASKED_ONE_BY_ONE: usize = 4;

/// What is known of the objects of some types where the IR says no more than that they are objects.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Objects {
    /// The shapes of the program that they may have.
    shapes: Arc<[ShapeId]>,
    /// Whether `JSON.parse` may have made one.
    may_be_dynamic: bool,
    /// Whether one may be of the library, and so have no shape.
    may_be_library: bool,
    /// Whether one may be an array or a tuple.
    may_be_list: bool,
}

impl ModuleCx<'_> {
    /// What is known of the objects of the types `types`.
    pub fn objects_of(&self, types: &[TypeId]) -> Objects {
        let is_library = |ty: &TypeId| may_be_library(&self.shared.types.borrow(), *ty);
        Objects {
            shapes: self.admitted(types),
            may_be_dynamic: self.admits_dynamic(types),
            may_be_library: types.iter().any(is_library),
            may_be_list: self.admits_list(types),
        }
    }

    /// The shapes that a value of one of the types `receivers` may have, in the order of their numbers. The shapes of the
    /// program do not change while it is lowered, so they are looked for once for each type.
    pub fn admitted(&self, receivers: &[TypeId]) -> Arc<[ShapeId]> {
        let of = |receiver: &TypeId| {
            let find = || self.find_admitted(*receiver);
            Arc::clone(self.shared.admitted.borrow_mut().entry(*receiver).or_insert_with(find))
        };
        match receivers {
            [receiver] => of(receiver),
            _ => receivers.iter().flat_map(|ty| of(ty).to_vec()).collect::<BTreeSet<_>>().into_iter().collect(),
        }
    }

    /// The modules share the answer for a type of the program. One that knows more of the type, as the interface that it
    /// comes from, finds its own.
    fn find_admitted(&self, receiver: TypeId) -> Arc<[ShapeId]> {
        let (types, shapes) = (self.shared.types.borrow(), self.shapes());
        let own = admits(&types, receiver);
        let by_all = self.shared.admitted_by_all.get(receiver.index() as usize);
        if let Some(known) = by_all.filter(|_| !types.has_other_promises()) {
            let (admitted, found) = known.get_or_init(|| {
                let (all, fits) = (self.shared.types_of_all(), self.shared.fits_of_all());
                let admitted = admits(all, receiver);
                let found = shapes.taken_by(all, std::slice::from_ref(&admitted), fits).into();
                (admitted, found)
            });
            if *admitted == own {
                return Arc::clone(found);
            }
        }
        shapes.taken_by(&types, &[own], &Fits::default()).into()
    }

    /// The shapes whose objects have the property `name`, in a field or from their class.
    pub fn with_property(&self, name: &str) -> Arc<[ShapeId]> {
        if let Some(known) = self.shared.having.borrow().get(name) {
            return Arc::clone(known);
        }
        let has = |id: &ShapeId| {
            let members = [Member::method(name), Member::getter(name), Member::setter(name)];
            let class = self.shared.instances.of_shape(*id);
            self.shapes().shapes[*id].layout.fields.iter().any(|field| property_name(&field.name) == name)
                || class.is_some_and(|key| members.into_iter().any(|member| self.owner(key, member).is_some()))
        };
        let found: Arc<[ShapeId]> = (0..self.shapes().shapes.len()).filter(has).collect();
        self.shared.having.borrow_mut().insert(name.to_owned(), Arc::clone(&found));
        found
    }

    /// The fields of the shape `id` that hold the properties `Object.keys` gives, in its order: none has a symbol as its
    /// key.
    fn enumerable(&self, id: ShapeId) -> Vec<&Placed> {
        let mut fields = own(&self.shapes().shapes[id].layout.fields);
        fields.retain(|field| !self.program().is_symbol_key(property_name(&field.name)));
        if let Some(key) = self.shared.instances.of_shape(id) {
            fields.retain(|field| !self.is_hidden(key, property_name(&field.name)));
        }
        fields
    }

    /// Whether the property `name` of the objects of the class `key` is one that an error has from its own class, which
    /// ECMAScript leaves out of the enumerable ones. `code` is of Node.js, where it is one of them.
    fn is_hidden(&self, key: ClassKey, name: &str) -> bool {
        let declares = |class: &ClassId| {
            let members = self.class_ast(*class).into_iter().flat_map(|class| &class.body);
            let mut keys = members.filter_map(|m| if let ClassMember::ClassProp(p) = m { Some(&p.key) } else { None });
            let file = self.program().classes[*class].file;
            keys.any(|key| key_name(self.shared.model, file, key).as_deref() == Some(name))
        };
        let classes = self.shared.instances.ancestry(key).into_iter().map(|key| self.instance(key).class);
        let declaring = classes.into_iter().find(declares);
        name != "code" && declaring.is_some_and(|c| self.program().declares_errors(self.program().classes[c].file))
    }
}

impl FunctionCx<'_, '_> {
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
            let fields: Vec<Placed> = f.cx.enumerable(id).into_iter().cloned().collect();
            for placed in &fields {
                let slot = f.slot(object, &(ty.clone(), placed.clone()));
                f.when_there(&slot, |f| then(f, property_name(&placed.name), &slot))?;
            }
            f.body.jump(next);
            Ok(())
        })?;
        // An `unknown` that `typeof` says is an object may be one of no shape: a promise has no property to list.
        if self.ty(object) == Type::Ptr {
            self.only_of_runtime(object, span)?;
            self.body.jump(next);
        } else {
            self.wrong_property("");
        }
        self.body.go_to(next);
        Ok(())
    }

    /// The enumerable properties of `object`, which has the shape `id` of type `ty`, with their places.
    pub fn enumerable_slots(&mut self, object: Value, ty: &Type, id: ShapeId) -> Vec<(String, Slot)> {
        let fields: Vec<Placed> = self.cx.enumerable(id).into_iter().cloned().collect();
        self.slots_of(object, ty, &fields)
    }

    /// The same with the own properties that are not enumerable.
    pub fn own_slots(&mut self, object: Value, ty: &Type, id: ShapeId) -> Vec<(String, Slot)> {
        let fields: Vec<Placed> = own(&self.cx.shapes().shapes[id].layout.fields).into_iter().cloned().collect();
        self.slots_of(object, ty, &fields)
    }

    fn slots_of(&mut self, object: Value, ty: &Type, fields: &[Placed]) -> Vec<(String, Slot)> {
        let slot = |placed: &Placed| {
            (property_name(&placed.name).to_owned(), self.slot(object, &(ty.clone(), placed.clone())))
        };
        fields.iter().map(slot).collect()
    }

    /// The place of the field `name` of the same object.
    pub fn slot_named(&mut self, object: Value, ty: &Type, id: ShapeId, name: &str) -> Option<Slot> {
        let fields = &self.cx.shapes().shapes[id].layout.fields;
        let placed = fields.iter().find(|field| property_name(&field.name) == name)?;
        Some(self.slot(object, &(ty.clone(), placed.clone())))
    }

    /// Lowers `each` for each shape that `object`, of one of the types `receivers`, may have, where it has it, with the
    /// type of the shape. The code goes on for an object of none of them, so `each` leaves its block.
    pub fn per_shape(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        span: Span,
        each: impl FnMut(&mut Self, &Type, ShapeId) -> Lower<()>,
    ) -> Lower<()> {
        let shapes = self.cx.admitted(receivers);
        self.per_shape_of(object, &shapes, span, each)
    }

    /// The same for each of `shapes`.
    pub fn per_shape_of(
        &mut self,
        object: Value,
        shapes: &[ShapeId],
        span: Span,
        mut each: impl FnMut(&mut Self, &Type, ShapeId) -> Lower<()>,
    ) -> Lower<()> {
        let mut views = Vec::new();
        for &shape in shapes {
            views.push((self.cx.own_shape_type(shape, span)?, shape));
        }
        // An object of a class is one of its superclass too, so the class asks first.
        views.sort_by_key(|(ty, _)| std::cmp::Reverse(self.cx.ancestors(ty)));
        // The question about a tuple changes with the others that it may be shown as (`array_reads.rs`).
        let has_place = |(ty, _): &(Type, ShapeId)| matches!(ty, Type::Struct(_)) && !self.cx.is_tuple(ty);
        if views.len() > ASKED_ONE_BY_ONE && views.iter().all(has_place) {
            return self.by_place(object, &views, each);
        }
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

    /// The same as `per_shape_of` for `views`, with one jump to the code of the shape of `object`.
    fn by_place(
        &mut self,
        object: Value,
        views: &[(Type, ShapeId)],
        mut each: impl FnMut(&mut Self, &Type, ShapeId) -> Lower<()>,
    ) -> Lower<()> {
        let shapes = views.iter().filter_map(|(ty, _)| if let Type::Struct(shape) = ty { Some(*shape) } else { None });
        let value = self.body.emit(Op::ShapeIndex { value: object, shapes: shapes.collect() }, Type::I32);
        let none = self.body.block();
        let blocks: Vec<BlockId> = views.iter().map(|_| self.body.block()).collect();
        let cases = (0..).zip(blocks.iter().map(|block| to(*block))).collect();
        self.body.end(Op::Switch { value, default: to(none), cases });
        for ((ty, id), block) in views.iter().zip(blocks) {
            self.body.go_to(block);
            each(self, ty, *id)?;
        }
        self.body.go_to(none);
        Ok(())
    }

    /// Whether `object`, of one of the types `receivers`, has a property that `is_named` accepts, its methods included,
    /// in `join`; the code goes on for an object of no shape of the program.
    pub fn property_in_shapes(
        &mut self,
        object: Value,
        (receivers, span): (&[TypeId], Span),
        join: BlockId,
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
}
