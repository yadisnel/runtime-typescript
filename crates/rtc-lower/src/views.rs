//! The elements of the typed arrays: numbers of a native width in the bytes of an `ArrayBuffer`, which are
//! an array of `u8` (`contracts/layouts.md`). `xs[i]` compares `i` with the bounds and reads the element here,
//! without a call, except the elements that no instruction reads.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_ir::inst::{BinaryOp, ConvertOp, IntCond, IntOp, Overflow};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, MemberExpr, MemberProp};
use rtc_swc::common::Span;
use rtc_types::intern::{Type as Checked, TypeId};

use crate::alloc::REGION_HEAP;
use crate::assign::Reference;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::dispatch::Holders;
use crate::instances::ClassKey;
use crate::keys::Key;
use crate::ssa::index;

/// The module that declares the classes.
const MODULE: &str = "rt:lang/typed_arrays.ts";
/// A method that each of the classes has.
const MAKE: &str = "make$";

/// How an element is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// The low bits of an integer.
    Signed,
    Unsigned,
    Float,
    /// A number that the runtime reads and writes.
    Runtime,
    /// 64 bits whose value is a `bigint`.
    BigInt,
    /// An unsigned byte that the runtime writes, since it takes the nearest value.
    Clamped,
}

/// The elements of a typed array class: its position in [`ELEMENTS`] is their number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Element {
    class: &'static str,
    ty: Type,
    held: Held,
}

/// Those of each class, in the order of `contracts/layouts.md`.
const ELEMENTS: [Element; 12] = [
    Element { class: "Int8Array", ty: Type::I8, held: Held::Signed },
    Element { class: "Uint8Array", ty: Type::I8, held: Held::Unsigned },
    Element { class: "Uint8ClampedArray", ty: Type::I8, held: Held::Clamped },
    Element { class: "Int16Array", ty: Type::I16, held: Held::Signed },
    Element { class: "Uint16Array", ty: Type::I16, held: Held::Unsigned },
    Element { class: "Int32Array", ty: Type::I32, held: Held::Signed },
    Element { class: "Uint32Array", ty: Type::I32, held: Held::Unsigned },
    Element { class: "Float16Array", ty: Type::I16, held: Held::Runtime },
    Element { class: "Float32Array", ty: Type::F32, held: Held::Float },
    Element { class: "Float64Array", ty: Type::F64, held: Held::Float },
    Element { class: "BigInt64Array", ty: Type::I64, held: Held::BigInt },
    Element { class: "BigUint64Array", ty: Type::I64, held: Held::BigInt },
];

impl Element {
    pub(crate) fn ty(&self) -> &Type {
        &self.ty
    }

    /// Whether it is an integer below 0 when its highest bit is 1.
    pub(crate) fn has_sign(&self) -> bool {
        self.held == Held::Signed
    }

    /// The bytes of one, as the power of two that they are.
    fn width_bits(&self) -> i64 {
        match self.ty {
            Type::I8 => 0,
            Type::I16 => 1,
            Type::I32 | Type::F32 => 2,
            _ => 3,
        }
    }

    /// The type of its value.
    fn value(&self) -> Type {
        if self.held == Held::BigInt { Type::BigInt } else { Type::F64 }
    }
}

/// The fields of a typed array, declared in [`MODULE`].
struct View {
    /// The bytes of its buffer.
    bytes: Value,
    /// The place of its first element, in elements.
    first: Value,
    /// How many it has, or more than any buffer when its length is the one its buffer allows.
    count: Value,
    /// Where its bytes end, or start when its length is the one its buffer allows.
    end: Value,
}

impl ModuleCx<'_> {
    /// The elements of the class `key` when it is one of the typed arrays or extends one.
    fn elements_of(&self, key: ClassKey) -> Option<&'static Element> {
        self.shared.instances.ancestry(key).into_iter().find_map(|key| {
            let class = &self.program().classes[self.instance(key).class];
            let module = self.program().module(class.file)?;
            ELEMENTS.iter().find(|element| module.name == MODULE && element.class == class.name)
        })
    }

    /// The classes of typed arrays that an object of one of the classes `classes` may be of, without those that extend
    /// another of them: no object is of the class they all extend, which has no elements.
    fn with_elements(&self, classes: &[ClassKey]) -> Vec<ClassKey> {
        let instances = &self.shared.instances;
        let of = |key: &ClassKey| instances.ancestry(*key).iter().any(|ancestor| classes.contains(ancestor));
        let found: Vec<ClassKey> =
            (0..instances.classes.len()).filter(|key| of(key) && self.elements_of(*key).is_some()).collect();
        let extends = |key: &ClassKey| instances.ancestry(*key)[1..].iter().any(|ancestor| found.contains(ancestor));
        found.iter().copied().filter(|key| !extends(key)).collect()
    }

    /// The elements that the first type argument of the call at `span` is the number of.
    pub fn elements_given(&self, span: Span) -> Lower<&'static Element> {
        let given = self.given(span).first().map(|ty| self.structure(*ty));
        let number =
            given.and_then(|ty| if let Checked::NumberLiteral(bits) = ty { Some(f64::from_bits(bits)) } else { None });
        let found = (0_u32..).zip(&ELEMENTS).find(|(position, _)| number == Some(f64::from(*position)));
        found.map_or_else(|| self.fail(span, "the elements of a typed array that is not known"), |(_, found)| Ok(found))
    }
}

/// The number of `element`.
fn number_of(element: &Element) -> u32 {
    index(ELEMENTS.iter().position(|other| other == element).unwrap_or_default())
}

impl FunctionCx<'_, '_> {
    /// The place `member` names in `object`, of one of the types `receivers`, when it is an element of a typed array.
    pub fn element_reference(
        &mut self,
        member: &MemberExpr,
        object: Value,
        receivers: &[TypeId],
    ) -> Lower<Option<Reference>> {
        let MemberProp::Computed(computed) = &member.prop else { return Ok(None) };
        if self.cx.keys(&computed.expr).iter().any(|key| matches!(key, Key::Text(_))) {
            return Ok(None);
        }
        let classes = self.views_of(object, receivers);
        // A typed array of a known class is read and written in place.
        let is_open = self.has_number_index(receivers) && (classes.is_empty() || self.may_be_list(object, receivers));
        // A place that the program writes may be a property that the types name.
        if classes.is_empty() && !(is_open && self.cx.is_position(member)) {
            return Ok(None);
        }
        let at = self.expr(&computed.expr)?;
        let at = self.as_float(at);
        if is_open {
            return Ok(Some(Reference::Indexed { object, receivers: receivers.to_vec(), at }));
        }
        Ok(Some(Reference::View {
            view: object,
            at,
            holders: Holders { classes, others: self.cx.may_lack(receivers, MAKE) },
        }))
    }

    /// The classes of typed arrays that `object`, of one of the types `receivers`, may be of.
    pub fn views_of(&self, object: Value, receivers: &[TypeId]) -> Vec<ClassKey> {
        self.cx.with_elements(&self.holders(object, receivers, Member::method(MAKE)).classes)
    }

    /// The element at `at` of `object`, a typed array of one of the classes `holders`: `undefined` when there is none.
    pub fn read_view(&mut self, object: Value, at: Value, holders: &Holders, span: Span) -> Lower<Value> {
        let elements = holders.classes.iter().filter_map(|key| self.cx.elements_of(*key));
        let types: Vec<Type> = elements.map(Element::value).chain([Type::Undefined]).collect();
        let ty = self.cx.union(&types);
        self.by_class(
            object,
            holders,
            (&ty, span),
            |f, key| {
                let (view, element) = f.seen_as(object, key, span)?;
                f.read_element_of((view, at), element, &ty, span)
            },
            |f| Ok(f.no_view(&ty)),
        )
    }

    /// Writes `value` in the element at `at` of `object`, a typed array of one of the classes `holders`. It does nothing
    /// when there is none.
    pub fn write_view(
        &mut self,
        (object, at): (Value, Value),
        holders: &Holders,
        value: Value,
        span: Span,
    ) -> Lower<()> {
        self.by_class(
            object,
            holders,
            (&Type::Undefined, span),
            |f, key| {
                let (view, element) = f.seen_as(object, key, span)?;
                f.write_element_of((view, at), element, value, span)?;
                Ok(f.undefined())
            },
            |f| Ok(f.no_view(&Type::Undefined)),
        )?;
        Ok(())
    }

    /// Throws the `ERR_BAD_CAST` of an object that has the members of a typed array and is none.
    fn no_view(&mut self, result: &Type) -> Value {
        self.is_no("typed array");
        self.never(result.clone())
    }

    /// `object` as one of the class `key`, a typed array, and its elements.
    fn seen_as(&mut self, object: Value, key: ClassKey, span: Span) -> Lower<(Value, &'static Element)> {
        let Some(element) = self.cx.elements_of(key) else { return self.fail(span, "an element of this value") };
        let ty = self.cx.class_type(key, span)?;
        Ok((self.cast(object, &ty), element))
    }

    fn read_element_of(
        &mut self,
        (view, at): (Value, Value),
        element: &Element,
        ty: &Type,
        span: Span,
    ) -> Lower<Value> {
        let (join, out) = self.join(ty.clone());
        let missing = self.body.block();
        let (bytes, place) = self.element_place(view, at, (element, missing), span)?;
        let value = self.load_element(bytes, place, element);
        let value = self.convert(value, ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(missing);
        let undefined = self.undefined();
        let undefined = self.convert(undefined, ty, span)?;
        self.body.jump_with(join, undefined);
        self.body.go_to(join);
        Ok(out)
    }

    fn write_element_of(
        &mut self,
        (view, at): (Value, Value),
        element: &Element,
        value: Value,
        span: Span,
    ) -> Lower<()> {
        let value = self.fitted(value, &element.value(), span)?;
        let next = self.body.block();
        let (bytes, place) = self.element_place(view, at, (element, next), span)?;
        self.store_element_of(bytes, place, element, value);
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Goes to `outside` when `at`, a `number`, is not the place of an element of `view`, and goes on when it is with the
    /// bytes and the place in them, in elements.
    fn element_place(
        &mut self,
        view: Value,
        at: Value,
        (element, outside): (&Element, rtc_ir::BlockId),
        span: Span,
    ) -> Lower<(Value, Value)> {
        let inside = self.body.block();
        let (int, exact) = self.exact_index(at);
        let View { bytes, first, count, end } = self.bytes_view(view, span)?;
        let length = self.length(bytes);
        // Unsigned, a negative index is above any length.
        let is_counted = self.compare(IntCond::Ult, int, count);
        let is_whole = self.compare(IntCond::Sle, end, length);
        let add = Op::Int { op: IntOp::Add, overflow: Overflow::Wrapping, unsigned: false, args: [first, int] };
        let place = self.body.emit(add, Type::I64);
        let bits = self.int(Type::I64, element.width_bits());
        let room = self.body.emit(Op::Binary { op: BinaryOp::Ushr, args: [length, bits] }, Type::I64);
        let is_held = self.compare(IntCond::Ult, place, room);
        let holds = [is_counted, is_whole, is_held]
            .into_iter()
            .fold(exact, |all, one| self.body.emit(Op::Binary { op: BinaryOp::Band, args: [all, one] }, Type::I1));
        self.body.branch(holds, inside, outside);
        self.body.go_to(inside);
        Ok((bytes, place))
    }

    /// The fields of `view`.
    fn bytes_view(&mut self, view: Value, span: Span) -> Lower<View> {
        let Type::Struct(shape) = self.ty(view) else { return self.fail(span, "an element of this value") };
        let mut field = |name: &str| {
            let fields = &self.cx.out.shapes[shape as usize].fields;
            let found = fields.iter().position(|field| field.name == name);
            let Some(position) = found else { return self.fail(span, "a typed array without its fields") };
            Ok(self.field_value(view, index(position)))
        };
        let [bytes, first, count, end] = [field("#bytes")?, field("#first")?, field("#count")?, field("#end")?];
        let bytes = self.cast(bytes, &Type::array(Type::I8));
        let [first, count, end] = [first, count, end].map(|number| self.whole(number));
        Ok(View { bytes, first, count, end })
    }

    /// The element at the place `place`, in elements, of `bytes`.
    fn load_element(&mut self, bytes: Value, place: Value, element: &Element) -> Value {
        let op = match element.held {
            Held::Signed => ConvertOp::Sitof,
            Held::Unsigned | Held::Clamped => ConvertOp::Uitof,
            Held::Float => ConvertOp::Fext,
            Held::Runtime | Held::BigInt => return self.call_for_element("get", bytes, (place, element), None),
        };
        let elements = self.cast(bytes, &Type::array(element.ty.clone()));
        let value = self.element(elements, place, &element.ty);
        if element.ty == Type::F64 {
            return value;
        }
        self.body.emit(Op::Convert { op, ty: Type::F64, arg: value }, Type::F64)
    }

    /// Writes `value` at the place `place`, in elements, of `bytes`.
    fn store_element_of(&mut self, bytes: Value, place: Value, element: &Element, value: Value) {
        self.check_writable(bytes);
        let narrow = |f: &mut Self, op, value| {
            f.body.emit(Op::Convert { op, ty: element.ty.clone(), arg: value }, element.ty.clone())
        };
        let value = match element.held {
            Held::Signed | Held::Unsigned => {
                let whole = self.int32_of(value);
                if element.ty == Type::I32 { whole } else { narrow(self, ConvertOp::Trunc, whole) }
            }
            Held::Float if element.ty == Type::F64 => value,
            Held::Float => narrow(self, ConvertOp::Ftrunc, value),
            Held::Clamped | Held::Runtime | Held::BigInt => {
                self.call_for_element("set", bytes, (place, element), Some(value));
                return;
            }
        };
        let elements = self.cast(bytes, &Type::array(element.ty.clone()));
        self.body.effect(Op::StoreElem { array: elements, index: place, value, barrier: false });
    }

    /// The call of the runtime that reads an element, or writes `value` in it.
    fn call_for_element(
        &mut self,
        what: &str,
        bytes: Value,
        (place, element): (Value, &Element),
        value: Option<Value>,
    ) -> Value {
        let bits = self.int(Type::I64, element.width_bits());
        let at = self.body.emit(Op::Binary { op: BinaryOp::Ishl, args: [place, bits] }, Type::I64);
        let (bytes, little) = (self.cast(bytes, &Type::Ptr), self.int(Type::I8, 1));
        let number = self.int(Type::I32, i64::from(number_of(element)));
        let is_big = element.held == Held::BigInt;
        let args = match value {
            None if is_big => {
                let region = self.int(Type::I8, REGION_HEAP);
                vec![bytes, number, at, little, region]
            }
            None => vec![bytes, number, at, little],
            Some(value) if is_big => vec![bytes, at, value, little],
            Some(value) => vec![bytes, number, at, value, little],
        };
        let kind = if is_big { "bigint" } else { "number" };
        self.call_runtime(&format!("rt_bytes_{what}_{kind}"), args)
    }

    /// The call at `span` of `name`, a function of `std/lang/native.ts` over bytes that is no call of the runtime; none
    /// for any other.
    pub fn over_bytes(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Option<Value>> {
        let value = match (name, args) {
            ("elementNumber", []) => {
                let element = self.cx.elements_given(span)?;
                self.number(f64::from(number_of(element)))
            }
            ("elementWidth", []) => {
                let element = self.cx.elements_given(span)?;
                self.number(f64::from(1_u32 << element.width_bits()))
            }
            ("bytesNew", [capacity]) => {
                let capacity = self.expr(capacity)?;
                let capacity = self.list_place(capacity, span)?;
                let region = self.cx.region_of(AllocationKind::Native, span)?;
                let region = if region == Decision::Stack { Decision::Arena } else { region };
                let bytes = self.new_array(&Type::I8, capacity, region);
                self.cast(bytes, &Type::Ptr)
            }
            ("bytesLength", [bytes]) => {
                let bytes = self.bytes(bytes)?;
                let length = self.length(bytes);
                self.as_number(length)
            }
            ("bytesLoad", [bytes, place]) => {
                let element = self.cx.elements_given(span)?;
                let bytes = self.bytes(bytes)?;
                let place = self.expr(place)?;
                let place = self.whole(place);
                self.load_element(bytes, place, element)
            }
            ("bytesStore", [bytes, place, value]) => {
                let element = self.cx.elements_given(span)?;
                let bytes = self.bytes(bytes)?;
                let place = self.expr(place)?;
                let place = self.whole(place);
                let value = self.expr(value)?;
                let value = self.fitted(value, &element.value(), span)?;
                self.store_element_of(bytes, place, element, value);
                self.undefined()
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    /// The bytes of the buffer of `array`, a typed array.
    pub fn bytes_of_view(&mut self, array: &Expr, span: Span) -> Lower<Value> {
        let receivers = self.checked(array)?;
        let receivers = self.cx.type_members(receivers);
        let object = self.expr(array)?;
        let holders =
            Holders { classes: self.views_of(object, &receivers), others: self.cx.may_lack(&receivers, MAKE) };
        self.by_class(
            object,
            &holders,
            (&Type::Ptr, span),
            |f, key| {
                let (view, _) = f.seen_as(object, key, span)?;
                let bytes = f.bytes_view(view, span)?.bytes;
                Ok(f.cast(bytes, &Type::Ptr))
            },
            |f| Ok(f.no_view(&Type::Ptr)),
        )
    }

    /// The value of `expr`, an `object` of the library, as the array of bytes that it is.
    pub fn bytes(&mut self, expr: &Expr) -> Lower<Value> {
        let bytes = self.expr(expr)?;
        Ok(self.cast(bytes, &Type::array(Type::I8)))
    }
}
