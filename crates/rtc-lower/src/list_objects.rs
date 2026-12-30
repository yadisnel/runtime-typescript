//! Arrays and tuples where the program has an object type that takes them: `object`, `{ length: number }` (009 FR-001).
//! The value is the same object, and no shape of the program tells what it is, so a read of its length asks the runtime.

use rtc_analysis::compat::may_be_list;
use rtc_analysis::layout::Absence;
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::Unsupported;
use crate::classes::Callable;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::dynamic::{OF_EVERY_ARRAY, OF_EVERY_OBJECT};
use crate::integers::is_number;
use crate::iterators::ITERATOR;
use crate::objects::{At, Slot};

const LENGTH: &str = "length";
/// The name, among those of the views, of the lists that are values of an object type.
const LISTS: &str = "@lists";

fn is_member(name: &str) -> bool {
    name == ITERATOR || OF_EVERY_ARRAY.contains(&name) || OF_EVERY_OBJECT.contains(&name)
}

impl ModuleCx<'_> {
    /// Whether an array or a tuple may be an object of one of the types `receivers`.
    pub fn admits_list(&self, receivers: &[TypeId]) -> bool {
        let (mut types, mut lists) = (self.shared.types.borrow_mut(), self.shared.lists.borrow_mut());
        receivers.iter().any(|ty| may_be_list(&types, *ty, is_member) && lists.admitted(&mut types, *ty))
    }
}

impl FunctionCx<'_, '_> {
    /// `list`, an array or a tuple, as an object of no known type.
    pub fn as_object(&mut self, list: Value, span: Span) -> Lower<Value> {
        self.cx.shared.views.borrow_mut().make(LISTS);
        if self.cx.program().has_called_lists() && matches!(self.body.type_of(list), Type::Array(_)) {
            // The call of its member takes it for an array of `unknown`.
            let unknowns = Type::array(self.cx.unknown());
            if self.ty(list) != unknowns {
                self.shown_array(list, &unknowns, span)?;
            }
        }
        Ok(self.cast(list, &Type::Ptr))
    }

    /// `object`, a list, as the array of `unknown` that it is shown as, for the call of a member or a write of
    /// its length. A tuple is no array: a member that only reads gets its elements, and one that changes them throws `ERR_BAD_CAST` (JD-054).
    pub fn listed(&mut self, object: Value, is_change: bool) -> Value {
        let unknown = self.cx.unknown();
        let element = self.cx.identity(&unknown);
        let (array, tuple) = (self.body.block(), self.body.block());
        let is_array = self.body.emit(Op::ArrayOf { object, element }, Type::I1);
        self.body.branch(is_array, array, tuple);
        self.body.go_to(tuple);
        if is_change {
            self.is_no("array");
            self.body.go_to(array);
            return self.cast(object, &Type::array(unknown));
        }
        let (join, out) = self.join(Type::array(unknown.clone()));
        let copy = self.unknown_list(object);
        self.body.jump_with(join, copy);
        self.body.go_to(array);
        let shown = self.cast(object, &Type::array(unknown));
        self.body.jump_with(join, shown);
        self.body.go_to(join);
        out
    }

    /// Whether `object`, of one of the types `receivers`, may be an array or a tuple.
    pub fn may_be_list(&self, object: Value, receivers: &[TypeId]) -> bool {
        let is_known = self.no_lists.contains(&object) || self.exact.contains_key(&object);
        if is_known || *self.body.type_of(object) != Type::Ptr {
            return false;
        }
        self.cx.admits_list(receivers)
    }

    /// Whether `method` never gives a list where the program reads one, of type `wanted`, or gives another list, as a
    /// `Map` of tuples that a `Map` of arrays is not. An
    /// object is never read as a list of known elements, although its type, as a `Record` has, may take one. An
    /// `unknown` may be that list.
    pub fn gives_no_list(&self, method: &Callable, wanted: &Type) -> bool {
        let is_none = |member: &Type| match member {
            Type::I1
            | Type::Str
            | Type::BigInt
            | Type::Decimal
            | Type::Symbol
            | Type::Closure(_)
            | Type::Undefined
            | Type::Null
            | Type::Ptr => true,
            Type::Array(_) => !self.cx.fits(member, wanted),
            Type::Struct(_) => !self.cx.is_tuple(member),
            _ => is_number(member),
        };
        let (given, lists) = (self.cx.members(&method.signature.ret), self.cx.members(wanted));
        if given.iter().any(|member| self.cx.is_never_list(member, wanted)) {
            return true;
        }
        let is_list = |member: &Type| matches!(member, Type::Array(_));
        let is_unknown = self.cx.is_unknown(&method.signature.ret);
        !is_unknown && !given.is_empty() && !lists.is_empty() && given.iter().all(is_none) && lists.iter().all(is_list)
    }

    /// Whether `object` may be a list whose length the property `name` is. Any other member of a list has no rule.
    pub fn may_have_length(&mut self, object: Value, (receivers, name, span): (&[TypeId], &str, Span)) -> bool {
        let is_index = name.parse::<u32>().is_ok();
        // An `Iterable` never gets a list without its view.
        if !(is_index || is_member(name)) || name == ITERATOR || !self.may_be_list(object, receivers) {
            return false;
        }
        if name != LENGTH {
            self.refuse_for_lists(format!("the member `{name}` of an object that may be a list"), span);
            return false;
        }
        // No list goes where the length is an `i32` or a text: that of a list is a `number`.
        let asked = self.property_type(receivers, name, span).ok().flatten();
        asked.is_none_or(|ty| self.cx.members(&ty).iter().any(|member| self.cx.fits(&Type::F64, member)))
    }

    /// The value, of type `result`, that `list` makes of `object` as an array of `unknown` when it is a list, and that
    /// `known` makes for any other object.
    pub fn as_list_or(
        &mut self,
        object: Value,
        (result, span): (&Type, Span),
        list: impl FnOnce(&mut Self, Value) -> Lower<Value>,
        known: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let with_copy = |f: &mut Self, object| {
            let elements = f.unknown_list(object);
            list(f, elements)
        };
        self.if_list_or(object, (result, span), with_copy, known)
    }

    /// The same with `list` given the object itself.
    pub fn if_list_or(
        &mut self,
        object: Value,
        (result, span): (&Type, Span),
        list: impl FnOnce(&mut Self, Value) -> Lower<Value>,
        known: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let converted = |f: &mut Self| {
            let value = list(f, object)?;
            f.convert(value, result, span)
        };
        self.when_list(object, result, converted, known)
    }

    /// The value, of type `result`, that `list` makes when `object` is a list, and that `known` makes for any other
    /// object.
    pub fn when_list(
        &mut self,
        object: Value,
        result: &Type,
        list: impl FnOnce(&mut Self) -> Lower<Value>,
        known: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let (join, out) = self.join(result.clone());
        let (inside, other) = (self.body.block(), self.body.block());
        let is_list = self.is_list_object(object);
        self.body.branch(is_list, inside, other);
        self.body.go_to(inside);
        let value = list(self)?;
        self.body.jump_with(join, value);
        self.body.go_to(other);
        let is_first = self.no_lists.insert(object);
        let value = known(self);
        if is_first {
            self.no_lists.remove(&object);
        }
        let value = value?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// Refuses `what` when the program has a list as a value of an object type.
    pub fn refuse_for_lists(&mut self, what: String, span: Span) {
        let unsupported = Unsupported { file: self.cx.file, span, what };
        self.cx.shared.views.borrow_mut().refuse(LISTS, unsupported);
    }

    /// Lowers `each` for the length of `object` when it is a list, and `known` for any other object, and joins the
    /// results, of type `result`.
    pub fn per_length<E: FnMut(&mut Self, Option<&Slot>) -> Lower<Option<Value>>>(
        &mut self,
        object: Value,
        result: &Type,
        each: &mut E,
        known: impl FnOnce(&mut Self, &mut E) -> Lower<Value>,
    ) -> Lower<Value> {
        let (join, out) = self.join(result.clone());
        let (list, other) = (self.body.block(), self.body.block());
        let length = self.call_runtime("rt_list_length", vec![object]);
        let zero = self.int(Type::I64, 0);
        let is_list = self.compare(IntCond::Sge, length, zero);
        self.body.branch(is_list, list, other);
        self.body.go_to(list);
        let place = Slot {
            object,
            field: 0,
            ty: Type::F64,
            absence: Absence::Never,
            is_accessor: false,
            at: At::Length(length),
        };
        let value = each(self, Some(&place))?;
        self.finish_path(join, value);
        self.body.go_to(other);
        let value = known(self, each)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }
}
