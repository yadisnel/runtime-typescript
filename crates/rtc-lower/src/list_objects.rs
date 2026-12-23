//! Arrays and tuples where the program has an object type that takes them: `object`, `{ length: number }` (009 FR-001).
//! The value is the same object, and no shape of the program tells what it is, so a read of its length asks the runtime.

use rtc_analysis::compat::may_be_list;
use rtc_analysis::layout::Absence;
use rtc_ir::inst::IntCond;
use rtc_ir::{Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::Unsupported;
use crate::context::{FunctionCx, Lower};
use crate::dynamic::{OF_EVERY_ARRAY, OF_EVERY_OBJECT};
use crate::iterators::ITERATOR;
use crate::objects::{At, Slot};

const LENGTH: &str = "length";
/// The name, among those of the views, of the lists that are values of an object type.
const LISTS: &str = "@lists";

fn is_member(name: &str) -> bool {
    name == ITERATOR || OF_EVERY_ARRAY.contains(&name) || OF_EVERY_OBJECT.contains(&name)
}

impl FunctionCx<'_, '_> {
    /// `list`, an array or a tuple, as an object of no known type.
    pub fn as_object(&mut self, list: Value) -> Value {
        self.cx.shared.views.borrow_mut().make(LISTS);
        self.cast(list, &Type::Ptr)
    }

    /// Whether `object`, of one of the types `receivers`, may be an array or a tuple.
    pub fn may_be_list(&self, object: Value, receivers: &[TypeId]) -> bool {
        let types = self.cx.shared.types.borrow();
        *self.body.type_of(object) == Type::Ptr
            && !self.no_lists.contains(&object)
            && receivers.iter().any(|ty| may_be_list(&types, *ty, is_member))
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
        }
        name == LENGTH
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
        let elements = |f: &mut Self| {
            let elements = f.unknown_list(object);
            let value = list(f, elements)?;
            f.convert(value, result, span)
        };
        self.when_list(object, result, elements, known)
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
