//! Arrays, tuples and strings seen as an `Iterable<T>` (009 FR-007). They have no `[Symbol.iterator]` to call, and the
//! code that goes over the `Iterable` does not know what it got. The IR type of an `Iterable<T>` is a shape of its own,
//! named after the type of the values. A list becomes an object of that shape, with the functions that give its length
//! and its elements. Any other object stays as it is, and the code that reads the values asks which of the two it has.

use std::collections::BTreeSet;

use rtc_analysis::escape::Region;
use rtc_ir::func::ITERABLE;
use rtc_ir::inst::IntCond;
use rtc_ir::{Field, Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Property, Type as Checked, TypeId, well_known};

use crate::Unsupported;
use crate::body::Var;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::iterators::ITERATOR;
use crate::ssa::index;
use crate::types::any_closure;

/// The module of `std/lang/` with the iterator of a list.
const ITERABLES: &str = "rt:lang/iterator.ts";

/// The value of the program that the view stands for.
const OBJECT: u32 = 0;
/// What the two functions take first: the list with the elements.
const LIST: u32 = 1;
/// The function that gives the length of the list.
const LENGTH: u32 = 2;
/// The function that gives an element of the list.
const ELEMENT: u32 = 3;

/// The views the program makes, and the code that would need the methods of a list in one.
#[derive(Debug, Default)]
pub(crate) struct Views {
    /// The names of the shapes that some list becomes.
    made: BTreeSet<String>,
    /// What has no rule when the shape of the name is one of them.
    uses: Vec<(String, Unsupported)>,
}

impl Views {
    /// Adds the views of another module.
    pub fn join(&mut self, next: Self) {
        self.made.extend(next.made);
        self.uses.extend(next.uses);
    }

    /// Notes that some list becomes a value of `name`.
    pub fn make(&mut self, name: &str) {
        self.made.insert(name.to_owned());
    }

    /// Notes that `what` has no rule for a list in `name`.
    pub fn refuse(&mut self, name: &str, what: Unsupported) {
        self.uses.push((name.to_owned(), what));
    }

    /// The constructs without a rule.
    pub fn unsupported(self) -> impl Iterator<Item = Unsupported> {
        let Self { made, uses } = self;
        uses.into_iter().filter(move |(name, _)| made.contains(name)).map(|(_, what)| what)
    }
}

/// What the iterator of an object of some types gives.
#[derive(Clone, Debug)]
pub(crate) struct Yields {
    /// The checker's types of the objects with a value that its `next` gives.
    pub yielded: Vec<TypeId>,
    /// The checker's types of all the objects that its `next` gives.
    pub results: Vec<TypeId>,
    /// The checker's types of the values.
    pub values: Vec<TypeId>,
}

/// A list that an iterator in use may be going over.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Walk {
    /// Whether it is, and not over any other object.
    pub is_list: Value,
    /// The position of the next element.
    at: Var,
}

impl ModuleCx<'_> {
    /// The checker's types of what the method `name` of an object of the types `types` returns.
    pub fn results_of(&self, types: &[TypeId], name: &str) -> Vec<TypeId> {
        let methods = self.properties(types, name).into_iter().filter_map(|p| self.callable(p.ty));
        methods.filter_map(|ty| self.result_of(ty)).collect()
    }

    /// What an iterator of one of the types `iterators` gives.
    pub fn yields(&self, iterators: &[TypeId]) -> Yields {
        let results = self.results_of(iterators, "next");
        let members: Vec<TypeId> = results.iter().flat_map(|ty| self.type_members(*ty)).collect();
        // The object of the last step has `done: true`, and its value is not one of the values of the iterator.
        let ends = |ty: &TypeId| self.properties(&[*ty], "done").iter().any(|p| p.ty == well_known::TRUE);
        let yielded: Vec<TypeId> = members.into_iter().filter(|ty| !ends(ty)).collect();
        let values = self.properties(&yielded, "value").into_iter().map(|p| p.ty).collect();
        Yields { yielded, results, values }
    }

    /// The checker's types of the elements of the lists among `types`.
    pub fn listed(&self, types: &[TypeId]) -> Vec<TypeId> {
        let members = types.iter().flat_map(|ty| self.type_members(*ty));
        let elements = members.flat_map(|member| match self.structure(member) {
            Checked::Array { element, .. } => vec![element],
            Checked::Tuple { elements, .. } => elements,
            Checked::String | Checked::Template { .. } | Checked::StringLiteral(_) => vec![well_known::STRING],
            _ => Vec::new(),
        });
        // The empty list `[]` has no element at all.
        elements.map(|ty| self.concrete(ty)).filter(|ty| *ty != well_known::NEVER).collect()
    }

    /// The type of an `Iterable` of the values of any of the types `types`.
    fn view_over(&mut self, types: &[TypeId], span: Span) -> Lower<Type> {
        let mut values = self.yields(&self.results_of(types, ITERATOR)).values;
        values.extend(self.listed(types));
        let members = values.into_iter().map(|ty| self.value_type(ty, span)).collect::<Lower<Vec<_>>>()?;
        let value = self.union(&members);
        Ok(self.view_of(&value))
    }

    /// The type of the objects of the type `id`, which has the properties `properties`, when a list is one of them: the
    /// only thing it asks for is an iterator.
    pub fn view_type(&mut self, id: TypeId, properties: &[Property], span: Span) -> Lower<Option<Type>> {
        let [only] = properties else { return Ok(None) };
        if only.name != ITERATOR || only.optional {
            return Ok(None);
        }
        let values = self.yields(&self.results_of(&[id], ITERATOR)).values;
        if values.is_empty() {
            return Ok(None);
        }
        let members = values.into_iter().map(|ty| self.value_type(ty, span)).collect::<Lower<Vec<_>>>()?;
        let value = self.union(&members);
        Ok(Some(self.view_of(&value)))
    }

    /// The type of an `Iterable` whose values are of type `value`.
    fn view_of(&mut self, value: &Type) -> Type {
        let field = |name: &str, ty| Field { name: name.to_owned(), ty, optional: false };
        let has_texts = self.members(value).contains(&Type::Str);
        let whole = if has_texts { self.union(&[Type::Ptr, Type::Str]) } else { Type::Ptr };
        let fields = vec![
            field("object", whole),
            field("list", Type::Ptr),
            field("length", Type::closure(vec![Type::Ptr], Type::I64)),
            field("element", Type::closure(vec![Type::Ptr, Type::I64], value.clone())),
        ];
        let name = format!("{ITERABLE}{}", self.identity(value));
        self.shape(&name, fields)
    }

    /// The type of an `Iterable` of the elements of `list`, an array, a tuple or a text.
    pub fn iterated_as(&mut self, list: &Type) -> Option<Type> {
        let element = match list {
            Type::Array(element) => (**element).clone(),
            Type::Str => Type::Str,
            Type::Struct(shape) => {
                self.tuple_size(list)?;
                let fields = self.out.shapes[*shape as usize].fields.iter().map(|field| field.ty.clone());
                let fields: Vec<Type> = fields.collect();
                self.union(&fields)
            }
            _ => return None,
        };
        Some(self.view_of(&element))
    }

    /// Whether `ty` is the type of an `Iterable`.
    pub fn is_view(&self, ty: &Type) -> bool {
        self.out.is_iterable(ty)
    }

    /// The type of the values of the `Iterable` type `view`.
    pub fn viewed(&self, view: &Type) -> Type {
        match self.field_of(view, ELEMENT as usize) {
            Type::Closure(signature) => signature.ret,
            other => other,
        }
    }

    /// Whether a value of type `member` can be seen as one of the type `target`, when one of them is an `Iterable`.
    pub fn fits_view(&self, member: &Type, target: &Type) -> bool {
        (self.is_view(member) && self.members(target).contains(&Type::Ptr)) || self.view_in(member, target).is_some()
    }

    /// The `Iterable` type among the members of `target` that takes a value of type `member`.
    fn view_in(&self, member: &Type, target: &Type) -> Option<Type> {
        let views = self.members(target).into_iter().filter(|ty| self.is_view(ty));
        views.into_iter().find(|view| {
            let value = self.viewed(view);
            let all = |ty: &Type| self.members(ty).iter().all(|m| self.fits(m, &value));
            match member {
                Type::Ptr => true,
                Type::Str => all(&Type::Str),
                // The elements of an array or of an `Iterable` that is always empty have no type.
                Type::Array(element) => **element == Type::Undefined || all(element),
                ty if self.is_view(ty) => self.viewed(ty) == Type::Undefined || all(&self.viewed(ty)),
                ty => self.tuple_size(ty).is_some_and(|size| (0..size).all(|at| all(&self.field_of(ty, at)))),
            }
        })
    }

    /// The members `flat` of a union without the type of any object, when an `Iterable` is one of them: that one takes
    /// every object already.
    pub fn without_viewed(&self, mut flat: Vec<Type>) -> Vec<Type> {
        if flat.iter().filter(|ty| self.is_view(ty)).count() == 1 && !flat.contains(&any_closure()) {
            flat.retain(|ty| *ty != Type::Ptr);
        }
        flat
    }
}

impl FunctionCx<'_, '_> {
    /// `value`, of one of the types `types`, some of them lists, as an `Iterable` of its values.
    pub fn any_iterable(&mut self, value: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        let view = self.cx.view_over(types, span)?;
        self.convert(value, &view, span)
    }

    /// `value` as a `target`, when one of the two is an `Iterable` or it is a match as a list of texts.
    pub fn as_view(&mut self, value: Value, target: &Type, span: Span) -> Lower<Option<Value>> {
        let source = self.ty(value);
        if let Some(view) = self.cx.view_in(&source, target) {
            let seen = match &source {
                Type::Ptr => self.cast(value, &view),
                ty if self.cx.is_view(ty) => self.seen_again(value, &view, span)?,
                Type::Str => {
                    let symbols = self.symbols(value, span)?;
                    self.view(value, symbols, &view, span)?
                }
                _ => self.view(value, value, &view, span)?,
            };
            return self.convert(seen, target, span).map(Some);
        }
        if self.cx.is_view(&source) && self.cx.members(target).contains(&Type::Ptr) {
            let takes_texts = self.cx.members(target).contains(&Type::Str);
            let whole = if takes_texts { self.seen_through(value) } else { self.whole_object(value)? };
            return self.convert(whole, target, span).map(Some);
        }
        if self.cx.is_match_as_texts(&source, target) {
            return self.texts_of_match(value, target, span).map(Some);
        }
        Ok(None)
    }

    /// Throws when `value`, of type `unknown`, is a list and the `target` it goes to has an `Iterable`: what the
    /// elements of the list are is not known there.
    pub fn refuse_raw_list(&mut self, value: Value, target: &Type) {
        let members = self.cx.members(target);
        if !members.iter().any(|ty| self.cx.is_view(ty)) {
            return;
        }
        let (object, next) = (self.body.block(), self.body.block());
        let wrong = self.body.block();
        let is_object = self.holds(value, |ty| *ty == Type::Ptr);
        self.body.branch(is_object, object, next);
        self.body.go_to(object);
        let held = self.payload(value, &Type::Ptr);
        let (array, zero) = (self.call_runtime("rt_value_is_array", vec![held]), self.int(Type::I8, 0));
        let is_list = self.compare(IntCond::Ne, array, zero);
        self.body.branch(is_list, wrong, next);
        self.body.go_to(wrong);
        let shown = self.string("Iterable");
        self.call_runtime("rt_cast_fail", vec![shown]);
        self.body.end(Op::Unreachable);
        self.body.go_to(next);
    }

    /// The characters of `text`.
    fn symbols(&mut self, text: Value, span: Span) -> Lower<Value> {
        let none = self.int(Type::I64, 0);
        let out = self.new_array(&Type::Str, none, Region::Heap);
        self.append(out, text, &[well_known::STRING], span)?;
        Ok(out)
    }

    /// The view of the type `view` of `object`, whose elements `list` has.
    fn view(&mut self, object: Value, list: Value, view: &Type, span: Span) -> Lower<Value> {
        let Type::Struct(shape) = view else { return self.fail(span, "a list as an object") };
        let name = self.cx.out.shapes[*shape as usize].name.clone();
        self.cx.shared.views.borrow_mut().made.insert(name);
        let functions = self.list_functions(&self.ty(list), &self.cx.viewed(view), span)?;
        // The list of the characters of a text is new, and the text may be in an arena.
        let beside = if self.ty(object) == Type::Str { object } else { list };
        let whole = self.cx.field_of(view, OBJECT as usize);
        let (object, list) = (self.kept_as(object, &whole), self.cast(list, &Type::Ptr));
        let made = self.alloc_beside(view.clone(), beside);
        self.store_field(made, OBJECT, object);
        self.store_field(made, LIST, list);
        for (field, function) in [LENGTH, ELEMENT].into_iter().zip(functions) {
            self.store_field(made, field, function);
        }
        Ok(made)
    }

    /// The functions that give the length of a list of type `list` and its element at a position, as a `value`.
    fn list_functions(&mut self, list: &Type, value: &Type, span: Span) -> Lower<[Value; 2]> {
        let of = self.cx.identity(list);
        let signature = Signature::new(vec![Type::Ptr], Type::I64);
        let length = self.closure_of(format!("@length.{of}"), (signature, None), span, |f, params| {
            let held = f.cast(params[0], list);
            let length = f.length_of(held);
            f.body.end(Op::Return(Some(length)));
            Ok(())
        })?;
        let signature = Signature::new(vec![Type::Ptr, Type::I64], value.clone());
        let name = format!("@element.{of}.{}", self.cx.identity(value));
        let element = self.closure_of(name, (signature, None), span, |f, params| {
            let held = f.cast(params[0], list);
            f.return_element(held, params[1], span)
        })?;
        Ok([length, element])
    }

    /// The length of `list`: an array, a tuple or a view of one of them.
    fn length_of(&mut self, list: Value) -> Value {
        let ty = self.ty(list);
        match &ty {
            Type::Array(_) => self.length(list),
            ty if self.cx.is_view(ty) => {
                let held = self.load_field(list, LIST, Type::Ptr);
                self.call_kept(list, LENGTH, vec![held])
            }
            ty => {
                let size = self.cx.tuple_size(ty).unwrap_or_default();
                self.int(Type::I64, i64::from(index(size)))
            }
        }
    }

    /// Returns the element at `at` of `list`, which has one there.
    fn return_element(&mut self, list: Value, at: Value, span: Span) -> Lower<()> {
        let ty = self.ty(list);
        let is_empty = match &ty {
            Type::Array(element) => **element == Type::Undefined,
            ty => self.cx.is_view(ty) && self.cx.viewed(ty) == Type::Undefined,
        };
        if is_empty && !self.cx.fits(&Type::Undefined, &self.ret) {
            self.body.end(Op::Unreachable);
            return Ok(());
        }
        let value = match &ty {
            Type::Array(element) => self.element(list, at, element),
            ty if self.cx.is_view(ty) => {
                let held = self.load_field(list, LIST, Type::Ptr);
                self.call_kept(list, ELEMENT, vec![held, at])
            }
            ty => return self.return_position(list, at, self.cx.tuple_size(ty).unwrap_or_default(), span),
        };
        self.return_value(value, span)
    }

    /// The same for a tuple of `size` elements.
    fn return_position(&mut self, tuple: Value, at: Value, size: usize, span: Span) -> Lower<()> {
        let ty = self.ty(tuple);
        for position in 0..size {
            let (inside, next) = (self.body.block(), self.body.block());
            let wanted = self.int(Type::I64, i64::from(index(position)));
            let is_here = self.compare(IntCond::Eq, at, wanted);
            self.body.branch(is_here, inside, next);
            self.body.go_to(inside);
            let value = self.load_field(tuple, index(position), self.cx.field_of(&ty, position));
            self.return_value(value, span)?;
            self.body.go_to(next);
        }
        self.body.end(Op::Unreachable);
        Ok(())
    }

    /// Calls the function in the field `field` of the view `view`.
    fn call_kept(&mut self, view: Value, field: u32, args: Vec<Value>) -> Value {
        let ty = self.cx.field_of(&self.ty(view), field as usize);
        let closure = self.load_field(view, field, ty.clone());
        let ret = if let Type::Closure(signature) = ty { signature.ret } else { ty };
        self.call_op(Op::CallIndirect { closure, args }, ret)
    }

    /// The `Iterable` `value` as one of the type `view`, whose values are of another type.
    fn seen_again(&mut self, value: Value, view: &Type, span: Span) -> Lower<Value> {
        let (join, out) = self.join(view.clone());
        let (list, other) = (self.body.block(), self.body.block());
        let is_list = self.is_list_view(value);
        self.body.branch(is_list, list, other);
        self.body.go_to(list);
        let whole = self.cx.field_of(&self.ty(value), OBJECT as usize);
        let object = self.load_field(value, OBJECT, whole);
        let seen = self.view(object, value, view, span)?;
        self.body.jump_with(join, seen);
        self.body.go_to(other);
        let same = self.cast(value, view);
        self.body.jump_with(join, same);
        self.body.go_to(join);
        Ok(out)
    }

    /// Whether the `Iterable` `value` is a view of a list, and not an object of the program.
    fn is_list_view(&mut self, value: Value) -> Value {
        let Type::Struct(shape) = self.ty(value) else { return self.boolean(false) };
        self.body.emit(Op::InstanceOf { value, shape }, Type::I1)
    }

    /// The value of the program that `value`, an object, is: an object, or a text too when it is an `Iterable` that a
    /// text can be.
    pub fn seen_through(&mut self, value: Value) -> Value {
        let ty = self.ty(value);
        if !self.cx.is_view(&ty) {
            return self.cast(value, &Type::Ptr);
        }
        let whole = self.cx.field_of(&ty, OBJECT as usize);
        let (join, out) = self.join(whole.clone());
        let (list, other) = (self.body.block(), self.body.block());
        let is_list = self.is_list_view(value);
        self.body.branch(is_list, list, other);
        self.body.go_to(list);
        let object = self.load_field(value, OBJECT, whole.clone());
        self.body.jump_with(join, object);
        self.body.go_to(other);
        let same = self.kept_as(value, &whole);
        self.body.jump_with(join, same);
        self.body.go_to(join);
        out
    }

    /// `value`, a text or an object, as a view whose first field is of type `whole` keeps it.
    fn kept_as(&mut self, value: Value, whole: &Type) -> Value {
        let ty = self.ty(value);
        if ty == *whole {
            return value;
        }
        let value = if ty == Type::Str { value } else { self.cast(value, &Type::Ptr) };
        let member = self.cx.members(whole).iter().position(|member| member == self.body.type_of(value));
        match (whole, member) {
            (Type::Union(union), Some(member)) => {
                self.body.emit(Op::MakeUnion { union: *union, member: index(member), value }, whole.clone())
            }
            _ => value,
        }
    }

    /// The object that `value`, an object, is, where a text has no place: a text throws.
    fn whole_object(&mut self, value: Value) -> Lower<Value> {
        let whole = self.seen_through(value);
        if self.ty(whole) == Type::Ptr {
            return Ok(whole);
        }
        self.per_member(whole, &Type::Ptr, |f, inner, member| {
            if *member == Type::Ptr {
                return Ok(Some(inner));
            }
            let shown = f.string("object");
            f.call_runtime("rt_cast_fail", vec![shown]);
            Ok(None)
        })
    }

    /// The number of elements of the list that `source` is, or its element at the place `at`: the functions
    /// `listedLength` and `listedAt` of `std/lang/`. The length is -1 when it is no list.
    pub fn listed_part(&mut self, source: &Expr, at: Option<&Expr>, span: Span) -> Lower<Value> {
        let source = self.expr(source)?;
        let ty = self.ty(source);
        let is_view = self.cx.is_view(&ty);
        if let Some(at) = at {
            let at = self.expr(at)?;
            let at = self.whole(at);
            if !is_view {
                return self.fail(span, "an element of an object that is no list");
            }
            let list = self.load_field(source, LIST, Type::Ptr);
            return Ok(self.call_kept(source, ELEMENT, vec![list, at]));
        }
        let none = self.int(Type::I64, -1);
        if !is_view {
            return Ok(self.as_number(none));
        }
        let (join, out) = self.join(Type::I64);
        let list = self.body.block();
        let is_list = self.is_list_view(source);
        let other = self.body.block();
        self.body.branch(is_list, list, other);
        self.body.go_to(other);
        self.body.jump_with(join, none);
        self.body.go_to(list);
        let length = self.length_of(source);
        self.body.jump_with(join, length);
        self.body.go_to(join);
        Ok(self.as_number(out))
    }

    /// `value` for code that has no rule for a list in an `Iterable`; `what` names it.
    pub fn never_a_list(&mut self, value: Value, what: &str, span: Span) -> Value {
        let ty = self.ty(value);
        let Type::Struct(shape) = ty else { return value };
        if !self.cx.is_view(&ty) {
            return value;
        }
        // The functions of this module ask whether it is a list first.
        if self.cx.program().module(self.cx.file).is_none_or(|module| module.name != ITERABLES) {
            let name = self.cx.out.shapes[shape as usize].name.clone();
            let unsupported = Unsupported { file: self.cx.file, span, what: what.to_owned() };
            self.cx.shared.views.borrow_mut().uses.push((name, unsupported));
        }
        self.cast(value, &Type::Ptr)
    }

    /// Starts to go over the `Iterable` `source`: the iterator that `iterator` gives, or `source` itself when it is a
    /// view of a list.
    pub fn walk(
        &mut self,
        source: Value,
        iterator: impl FnOnce(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<(Value, Walk)> {
        let at = self.body.var(Type::I64);
        let start = self.int(Type::I64, 0);
        self.body.set(at, start);
        let (join, out) = self.join(Type::Ptr);
        let other = self.body.block();
        let list = self.body.block();
        let is_list = self.is_list_view(source);
        let object = self.cast(source, &Type::Ptr);
        self.body.branch(is_list, list, other);
        self.body.go_to(list);
        self.body.jump_with(join, object);
        self.body.go_to(other);
        let iterator = iterator(self, object)?;
        self.body.jump_with(join, iterator);
        self.body.go_to(join);
        Ok((out, Walk { is_list, at }))
    }

    /// The next element, of type `value`, of the view of a list `object`; goes to `ended` when there are no more.
    pub fn next_element(&mut self, object: Value, walk: Walk, value: &Type, ended: rtc_ir::BlockId) -> Value {
        let view = self.cx.view_of(value);
        let view = self.cast(object, &view);
        let list = self.load_field(view, LIST, Type::Ptr);
        let (at, length) = (self.body.get(walk.at), self.length_of(view));
        let more = self.body.block();
        let has_more = self.compare(IntCond::Slt, at, length);
        self.body.branch(has_more, more, ended);
        self.body.go_to(more);
        let next = self.following(at);
        self.body.set(walk.at, next);
        self.call_kept(view, ELEMENT, vec![list, at])
    }
}
