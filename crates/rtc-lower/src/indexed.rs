//! Reads by index of a value whose type has an index signature by number, such as `ArrayLike<T>` (009 FR-001). The value
//! may be a list, an object with a property for each of its places, one that `JSON.parse` made, or a typed array, so the
//! code asks which one it is.

use rtc_analysis::escape::Region;
use rtc_ir::inst::FloatCond;
use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{NUMBER_INDEX_KEY, TypeId};

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower};
use crate::dispatch::Holders;
use crate::shape_walk::array_index;

/// The index that an access reads.
#[derive(Clone, Debug)]
pub(crate) struct Index {
    /// The index, a `number`.
    pub at: Value,
    /// Its name, when the program writes it.
    pub name: Option<String>,
}

impl FunctionCx<'_, '_> {
    /// The index that the property `name` is.
    pub fn written_index(&mut self, name: &str) -> Option<Index> {
        let number = name.parse::<f64>().ok()?;
        Some(Index { at: self.number(number), name: Some(name.to_owned()) })
    }

    /// Whether some of `receivers` has an index signature by number.
    pub fn has_number_index(&self, receivers: &[TypeId]) -> bool {
        !self.cx.properties(receivers, NUMBER_INDEX_KEY).is_empty()
    }

    /// The value at `index` of `object`, of one of the types `receivers`, which have an index signature by number:
    /// `undefined` when it has none.
    pub fn read_indexed(&mut self, object: Value, receivers: &[TypeId], index: &Index, span: Span) -> Lower<Value> {
        let elements = self.property_type(receivers, NUMBER_INDEX_KEY, span)?;
        let ty = self.cx.union(&elements.into_iter().chain([Type::Undefined]).collect::<Vec<_>>());
        let holders = Holders { classes: self.views_of(object, receivers), others: true };
        self.by_class(
            object,
            &holders,
            (&ty, span),
            |f, key| {
                let view = Holders { classes: vec![key], others: false };
                let element = f.read_view(object, index.at, &view, span)?;
                let held = f.ty(element);
                // A typed array of other elements is no value of these types.
                if f.cx.members(&held).iter().all(|member| f.cx.fits(member, &ty)) {
                    f.convert(element, &ty, span)
                } else {
                    Ok(f.never(ty.clone()))
                }
            },
            |f| {
                if !f.may_be_list(object, receivers) {
                    return f.unlisted_place(object, receivers, index, (&ty, span));
                }
                f.when_list(
                    object,
                    &ty,
                    |f| f.list_element(object, index.at, &ty, span),
                    |f| f.unlisted_place(object, receivers, index, (&ty, span)),
                )
            },
        )
    }

    /// The same for an object that is no list, as a `ty`.
    fn unlisted_place(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        index: &Index,
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        if !self.may_be_dynamic(object, receivers) {
            return self.read_numbered(object, receivers, index, (ty, span));
        }
        let key = match &index.name {
            Some(name) => self.string(name),
            None => self.text_of(index.at, &[], REGION_HEAP, span)?,
        };
        self.dynamic_or(object, key, (ty, span), |f| f.read_numbered(object, receivers, index, (ty, span)))
    }

    /// The same for an object of one of the shapes of the program, whose places are properties with a number for a name.
    fn read_numbered(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        index: &Index,
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        if let Some(name) = &index.name {
            return self.read_name(object, receivers, name, (ty, span));
        }
        let (join, out) = self.join(ty.clone());
        for (number, name) in self.numbered_names(receivers) {
            let (here, next) = (self.body.block(), self.body.block());
            let wanted = self.number(f64::from(number));
            let is_here = self.float(FloatCond::Eq, index.at, wanted);
            self.body.branch(is_here, here, next);
            self.body.go_to(here);
            let value = self.read_name(object, receivers, &name, (ty, span))?;
            self.body.jump_with(join, value);
            self.body.go_to(next);
        }
        let missing = self.undefined_as(ty, span)?;
        self.body.jump_with(join, missing);
        self.body.go_to(join);
        Ok(out)
    }

    /// The value of the property `name`, which the types of `object` do not have, as a `ty`.
    fn read_name(
        &mut self,
        object: Value,
        receivers: &[TypeId],
        name: &str,
        (ty, span): (&Type, Span),
    ) -> Lower<Value> {
        self.with_shape_field(object, (receivers, name, span), ty, |f, value| {
            let Some(value) = value else { return f.undefined_as(ty, span).map(Some) };
            let held = f.ty(value);
            if f.cx.members(&held).iter().any(|member| f.cx.fits(member, ty)) {
                f.convert(value, ty, span).map(Some)
            } else {
                Ok(None)
            }
        })
    }

    /// The names of the places that an object of the program may have in one of the types `receivers`, with their numbers.
    fn numbered_names(&self, receivers: &[TypeId]) -> Vec<(u32, String)> {
        let shapes = self.cx.shapes();
        let admitted = shapes.admitted(&self.cx.shared.types.borrow(), receivers);
        let properties = admitted.into_iter().flat_map(|shape| &shapes.shapes[shape].properties);
        let mut names: Vec<(u32, String)> =
            properties.filter_map(|property| Some((array_index(&property.name)?, property.name.clone()))).collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    fn undefined_as(&mut self, ty: &Type, span: Span) -> Lower<Value> {
        let undefined = self.undefined();
        self.convert(undefined, ty, span)
    }

    /// The element at `at`, a `number`, of `object`, an array or a tuple, as a `ty`.
    pub fn list_element(&mut self, object: Value, at: Value, ty: &Type, span: Span) -> Lower<Value> {
        let kept: Vec<Type> = self.cx.members(ty).into_iter().filter(|member| *member != Type::Undefined).collect();
        let element = self.cx.union(&kept);
        let (join, out) = self.join(ty.clone());
        let (same, other) = (self.body.block(), self.body.block());
        let list = self.cast(object, &Type::Ptr);
        let identity = self.cx.identity(&element);
        let is_same = self.body.emit(Op::ArrayOf { object: list, element: identity }, Type::I1);
        self.body.branch(is_same, same, other);
        self.body.go_to(same);
        let array = self.cast(list, &Type::array(element.clone()));
        let value = self.read_element(array, at, &element, span)?;
        let value = self.fitted_back(value, ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(other);
        let value = self.unknown_element(list, at, span)?;
        let value = self.fitted_back(value, ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// The element at `at` of `list`, whose elements are kept in a way that its type does not tell, as an `unknown`.
    fn unknown_element(&mut self, list: Value, at: Value, span: Span) -> Lower<Value> {
        self.cx.hold(&Type::Ptr);
        let unknown = self.cx.unknown();
        let length = self.call_runtime("rt_list_length", vec![list]);
        self.read_within(length, at, &unknown, span, |f, at| {
            let one = f.int(Type::I64, 1);
            let made = f.new_array(&unknown, one, Region::Heap);
            let into = f.cast(made, &Type::Ptr);
            f.call_runtime("rt_json_element", vec![list, at, into]);
            let first = f.int(Type::I64, 0);
            f.element(made, first, &unknown)
        })
    }
}
