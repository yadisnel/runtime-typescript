//! Conversions of a value to another type: into a union, out of one after narrowing, to a boolean.

use rtc_analysis::escape::Region;
use rtc_ir::inst::{BinaryOp, FloatCond, IntCond, UnaryOp};
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::common::Span;

use crate::body::to;
use crate::casts::kind_name;
use crate::context::{FunctionCx, Lower};
use crate::integers::native_of;
use crate::ssa::index;
use crate::types::{any_closure, is_unit};

impl FunctionCx<'_, '_> {
    /// `value` as a `target`. The checker accepted the move, so a member of a union that `target` does not have is
    /// one the value cannot hold here, but for a primitive behind an object type: a `{ toString(): string }` may be one,
    /// and passes for a type of optional properties, whose values are objects. That throws.
    pub fn convert(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let source = self.ty(value);
        if source == *target {
            return Ok(value);
        }
        if self.body.is_dead() {
            return Ok(self.never(target.clone()));
        }
        if source == Type::Ptr && self.cx.takes_unknown_list(target) {
            let list = self.unknown_list(value);
            return self.convert(list, target, span);
        }
        if let Type::Union(_) = source {
            return self.convert_union(value, target, span);
        }
        if let Some(value) = self.number_as_unknown(value, target) {
            return Ok(value);
        }
        if let (Type::Union(union), Some(member)) = (target, self.member_index(target, &source)) {
            return Ok(self.body.emit(Op::MakeUnion { union: *union, member, value }, target.clone()));
        }
        if let Some(held) = self.cx.held(&source) {
            let inner = self.load_field(value, 0, held);
            return self.convert(inner, target, span);
        }
        if let Some(shown) = self.shown(value, target, span)? {
            return self.convert(shown, target, span);
        }
        if let Some(array) = self.fresh_as(value, target, span)? {
            return self.convert(array, target, span);
        }
        if let Some(value) = self.converted_number(value, target, span)? {
            return Ok(value);
        }
        if self.cx.takes_any_object(target) && (source.is_object() || matches!(source, Type::Closure(_))) {
            let value = self.held_by_unknown(value, span)?;
            return self.convert(value, target, span);
        }
        if let Some(list) = self.cx.list_of_tuple(&source, target) {
            let list = self.list_from_tuple(value, &list, span)?;
            return self.convert(list, target, span);
        }
        if let (Type::Closure(from), Some(to)) = (&source, self.cx.closure_in(target)) {
            let adapted = self.adapted(value, from, &to, span)?;
            return self.convert(adapted, target, span);
        }
        self.convert_object(value, target, span)
    }

    /// The same where the checker has seen which members of its union `value` may hold here.
    pub fn convert_narrowed(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let source = self.ty(value);
        if matches!(source, Type::Union(_)) && source != *target && !self.body.is_dead() {
            return self.convert_member(value, target, span);
        }
        self.convert(value, target, span)
    }

    /// The same for an object that `target` takes in another form.
    fn convert_object(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let source = self.ty(value);
        if let Some(value) = self.in_holder(value, target, span)? {
            return Ok(value);
        }
        if self.cx.is_list(&source) && self.cx.members(target).contains(&Type::Ptr) {
            let object = self.as_object(value, span)?;
            return self.convert(object, target, span);
        }
        if let Some(value) = self.as_view(value, target, span)? {
            return Ok(value);
        }
        if self.cx.is_view(&source) && self.cx.members(target).iter().any(|member| self.cx.is_list(member)) {
            // An `Iterable` that the program knows to be a list is the list that it was made from.
            let (whole, unknown) = (self.seen_through(value), self.cx.unknown());
            let whole = self.convert(whole, &unknown, span)?;
            return self.convert(whole, target, span);
        }
        if self.cx.is_view(&source) && self.cx.members(target).contains(&Type::Str) {
            // An `Iterable` that the program knows to be a text, when the type is one that a text can have.
            let whole = self.seen_through(value);
            if self.cx.members(&self.ty(whole)).contains(&Type::Str) {
                let text = self.convert(whole, &Type::Str, span)?;
                return self.convert(text, target, span);
            }
        }
        if self.cx.is_tuple(&source) && self.cx.members(target).iter().any(|m| matches!(m, Type::Array(_))) {
            return self.cannot(target, span, "a tuple as an array");
        }
        if let Some(array) = self.cx.narrower_array_in(&source, target) {
            let list = self.shown_array(value, &array, span)?;
            return self.convert(list, target, span);
        }
        self.cannot(target, span, format!("a conversion from {source} to {target}"))
    }

    /// A value that no `target` is: `what` is not compiled. In the code for a class that the object may be of, that class
    /// does not take the value, so the object is of another one; if it is not, the program throws.
    fn cannot(&mut self, target: &Type, span: Span, what: impl Into<String>) -> Lower<Value> {
        if !self.is_guessed {
            return self.fail(span, what);
        }
        self.is_none_of(target);
        Ok(self.never(target.clone()))
    }

    /// `value`, a promise, an array or a tuple, as the wider one that `target` has, or an object with a `then` as its promise.
    fn shown(&mut self, value: Value, target: &Type, span: Span) -> Lower<Option<Value>> {
        let source = self.ty(value);
        if let (Type::Promise(_), Some(promise)) = (&source, self.cx.promise_in(target)) {
            return self.shown_promise(value, &promise, span).map(Some);
        }
        if let (true, Some(promise)) = (self.cx.adopts(&source, target), self.cx.promise_in(target)) {
            return self.as_promise(value, &promise, target, span).map(Some);
        }
        if let Some(tuple) = self.cx.tuple_in(&source, target) {
            return self.shown_tuple(value, &tuple, span).map(Some);
        }
        // Nothing else has a new `[]` yet, so it is made as the array that it goes for.
        let is_new = source == Type::array(Type::Undefined) && self.fresh.contains_key(&value);
        self.cx
            .array_in(&source, target)
            .filter(|_| !is_new)
            .map(|array| self.shown_array(value, &array, span))
            .transpose()
    }

    /// `value`, an object or a function, as the member of `unknown` or `object` that holds it.
    fn held_by_unknown(&mut self, value: Value, span: Span) -> Lower<Value> {
        let source = self.ty(value);
        if self.cx.is_list(&source) {
            return self.as_object(value, span);
        }
        if matches!(source, Type::Promise(_)) {
            // What waits for an `unknown` reads it as a promise of any value.
            let shown = Type::promise(self.cx.unknown());
            let value = self.promise_as(value, &shown, span)?;
            return Ok(self.cast(value, &Type::Ptr));
        }
        if source.is_object() {
            return Ok(self.seen_through(value));
        }
        // Code that asks for a function may adapt it.
        self.cx.hold(&source);
        Ok(self.cast(value, &any_closure()))
    }

    /// The value of a literal `[…]` as an array type of `target`, where the literal had no type but its own. Nothing
    /// else has the literal yet, so a new array is the same one for the program.
    pub fn fresh_as(&mut self, value: Value, target: &Type, span: Span) -> Lower<Option<Value>> {
        let Some(region) = self.fresh.get(&value).copied() else { return Ok(None) };
        // The frame takes tuples and no arrays.
        let region = if region == Region::Stack { Region::Arena } else { region };
        let ty = self.ty(value);
        let size = self.cx.tuple_size(&ty).unwrap_or_default();
        let fields: Vec<Type> = (0..size).map(|at| self.cx.field_of(&ty, at)).collect();
        let takes = |element: &Type| fields.iter().all(|field| self.cx.fits(field, element));
        let elements = self.cx.members(target).into_iter().filter_map(|ty| match ty {
            Type::Array(element) => Some(*element),
            _ => None,
        });
        let Some(element) = elements.into_iter().find(takes) else { return Ok(None) };
        let capacity = self.int(Type::I64, i64::from(index(size)));
        let array = self.new_array(&element, capacity, region);
        if size > 0 {
            for part in self.positions(value, span)? {
                self.append_value(array, part, span)?;
            }
        }
        Ok(Some(array))
    }

    /// `value`, of a union, as a `target`: it throws when it holds what no `target` is.
    fn convert_union(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        // The library gives values of type `any`, which TypeScript takes for any other one.
        let is_any = self.cx.is_unknown(&self.ty(value)) && !self.cx.is_unknown(target);
        let value = if is_any { self.taken(value, target, true) } else { self.without_primitives(value, target) };
        if self.body.is_dead() {
            return Ok(self.never(target.clone()));
        }
        self.convert_member(value, target, span)
    }

    /// `value`, of a union type, as a `target`.
    fn convert_member(&mut self, value: Value, target: &Type, span: Span) -> Lower<Value> {
        let source = self.ty(value);
        let is_any = self.cx.takes_any_number(&source);
        let takes = |m: &Type| {
            let is_wider = !is_any && self.cx.narrower_array_in(m, target).is_some();
            is_wider || self.cx.fits(m, target) || self.cx.is_match_as_texts(m, target)
        };
        let (shared, others): (Vec<Type>, Vec<Type>) = self.cx.members(&source).into_iter().partition(takes);
        // TypeScript takes a tuple for an array, and here they are two kinds of object.
        let takes_array = self.cx.members(target).iter().any(|m| matches!(m, Type::Array(_)));
        if takes_array && others.iter().any(|m| self.cx.is_tuple(m)) {
            return self.cannot(target, span, "a tuple as an array");
        }
        if self.cx.is_unknown(&source) && !self.cx.is_unknown(target) {
            self.refuse_raw_list(value, target);
            if self.cx.narrows_to_list(target) || self.cx.takes_unknown_list_or_object(target) {
                return self.per_member(value, target, |f, inner, member| match member {
                    Type::Ptr => f.convert_unknown(inner, target, span).map(Some),
                    _ => f.member_as((inner, member), (target, &shared), span),
                });
            }
        }
        if takes_array && others.iter().any(|m| self.cx.is_open_object(m)) {
            self.refuse_other_list(value, target);
        }
        if let Some(promise) = self.cx.promise_in(target).filter(|_| others.contains(&Type::Ptr)) {
            return self.told_promise(value, (&promise, target), span);
        }
        match shared.as_slice() {
            [Type::F64] if is_any && self.cx.members(target).contains(&Type::F64) => {
                let number = self.number_held(value);
                self.convert(number, target, span)
            }
            [] => self.cannot(target, span, format!("a conversion from {source} to {target}")),
            [only] if !is_any || *only != Type::F64 => {
                if !others.is_empty() {
                    self.refuse(value, &others, target);
                }
                let inner = self.payload(value, only);
                self.convert(inner, target, span)
            }
            _ if is_any => {
                self.per_member(value, target, |f, inner, member| f.member_as((inner, member), (target, &shared), span))
            }
            _ => self.per_member(value, target, |f, inner, member| {
                if shared.contains(member) { f.convert(inner, target, span).map(Some) } else { Ok(None) }
            }),
        }
    }

    /// `object`, which an `unknown` holds, as a `target` that has lists.
    fn convert_unknown(&mut self, object: Value, target: &Type, span: Span) -> Lower<Value> {
        if self.cx.narrows_to_list(target) {
            return self.known_list(object, target, span);
        }
        let as_list = |f: &mut Self| {
            let list = f.unknown_list(object);
            f.convert(list, target, span)
        };
        self.when_list(object, target, as_list, |f| f.convert(object, target, span))
    }

    /// Throws when `value`, which `Array.isArray` says is an array, is held as an object: its elements are not of the type
    /// of the arrays of its union, and an object type as `Iterable<number>` took it.
    fn refuse_other_list(&mut self, value: Value, target: &Type) {
        let (wrong, next) = (self.body.block(), self.body.block());
        let ty = self.ty(value);
        let open: Vec<Type> = self.cx.members(&ty).into_iter().filter(|m| self.cx.is_open_object(m)).collect();
        let is_object = self.holds(value, |ty| open.contains(ty));
        self.body.branch(is_object, wrong, next);
        self.body.go_to(wrong);
        let arrays = self.cx.members(target).into_iter().filter_map(|member| match member {
            Type::Array(element) => Some(format!("{}[]", kind_name(&element))),
            _ => None,
        });
        let shown: Vec<String> = arrays.collect();
        self.is_no(&shown.join(" | "));
        self.body.go_to(next);
    }

    /// The index of `member` in the union `union`.
    pub fn member_index(&self, union: &Type, member: &Type) -> Option<u32> {
        self.cx.members(union).iter().position(|m| m == member).map(index)
    }

    /// The value of a union that holds its member `member`.
    pub fn payload(&mut self, value: Value, member: &Type) -> Value {
        match member {
            Type::Null => self.body.emit(Op::Null, Type::Null),
            Type::Undefined => self.undefined(),
            member => {
                let union = self.ty(value);
                let index = self.member_index(&union, member).unwrap_or_default();
                self.body.emit(Op::UnionPayload { value, member: index }, member.clone())
            }
        }
    }

    pub fn tag(&mut self, value: Value) -> Value {
        self.body.emit(Op::Unary { op: UnaryOp::UnionTag, arg: value }, Type::I32)
    }

    /// Lowers `each` for the member a union value holds, and joins the results, of type `result`. A member for which
    /// `each` gives none is one the value cannot hold.
    pub fn per_member(
        &mut self,
        value: Value,
        result: &Type,
        mut each: impl FnMut(&mut Self, Value, &Type) -> Lower<Option<Value>>,
    ) -> Lower<Value> {
        let union = self.ty(value);
        let members = self.cx.members(&union);
        let tag = self.tag(value);
        let blocks: Vec<BlockId> = members.iter().map(|_| self.body.block()).collect();
        let join = self.body.block();
        let out = self.body.block_param(join, result.clone());
        let default = to(blocks[blocks.len() - 1]);
        let cases = blocks[..blocks.len() - 1].iter().enumerate().map(|(i, b)| (i64::from(index(i)), to(*b)));
        self.body.end(Op::Switch { value: tag, default, cases: cases.collect() });
        for (member, block) in members.iter().zip(blocks) {
            self.body.go_to(block);
            let inner = self.payload(value, member);
            match each(self, inner, member)? {
                Some(value) => self.body.jump_with(join, value),
                None => self.is_none_of(result),
            }
        }
        self.body.go_to(join);
        Ok(out)
    }

    /// Whether a union value holds one of the members `picked` accepts.
    pub fn holds(&mut self, value: Value, picked: impl Fn(&Type) -> bool) -> Value {
        let ty = self.ty(value);
        let members = self.cx.members(&ty);
        let matching: Vec<usize> = (0..members.len()).filter(|i| picked(&members[*i])).collect();
        if matching.len() == members.len() || matching.is_empty() {
            return self.boolean(!matching.is_empty());
        }
        let tag = self.tag(value);
        let mut out = None;
        for member in matching {
            let member = self.int(Type::I32, i64::from(index(member)));
            let equal = self.body.emit(Op::Icmp { cond: IntCond::Eq, args: [tag, member] }, Type::I1);
            out = Some(out.map_or(equal, |before| self.binary(BinaryOp::Bor, before, equal, Type::I1)));
        }
        out.unwrap_or(tag)
    }

    /// The `ToBoolean` of ECMAScript.
    pub fn truthy(&mut self, value: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        match &ty {
            Type::I1 => Ok(value),
            ty if native_of(ty).is_some() => self.native_truth(value, span),
            Type::F64 => {
                // Neither zero nor NaN: both comparisons are false with a NaN.
                let zero = self.number(0.0);
                let less = self.float(FloatCond::Lt, value, zero);
                let greater = self.float(FloatCond::Gt, value, zero);
                Ok(self.binary(BinaryOp::Bor, less, greater, Type::I1))
            }
            Type::Str => {
                let empty = self.string("");
                let is_empty = self.binary(BinaryOp::Streq, value, empty, Type::I1);
                Ok(self.not(is_empty))
            }
            Type::BigInt => {
                let zero = self.body.emit(Op::Bigconst("0".to_owned()), Type::BigInt);
                let is_zero = self.equal_bigints(value, zero);
                Ok(self.not(is_zero))
            }
            Type::Union(_) => self.per_member(value, &Type::I1, |f, inner, _| f.truthy(inner, span).map(Some)),
            Type::Closure(_) | Type::Symbol => Ok(self.boolean(true)),
            ty if self.cx.is_view(ty) => {
                let whole = self.seen_through(value);
                self.truthy(whole, span)
            }
            ty if ty.is_object() => Ok(self.boolean(true)),
            ty if is_unit(ty) => Ok(self.boolean(false)),
            ty => self.fail(span, format!("the truth of a value of type {ty}")),
        }
    }

    pub fn not(&mut self, value: Value) -> Value {
        self.body.emit(Op::Unary { op: UnaryOp::Bnot, arg: value }, Type::I1)
    }

    pub fn binary(&mut self, op: BinaryOp, left: Value, right: Value, ty: Type) -> Value {
        self.body.emit(Op::Binary { op, args: [left, right] }, ty)
    }

    pub fn float(&mut self, cond: FloatCond, left: Value, right: Value) -> Value {
        self.body.emit(Op::Fcmp { cond, args: [left, right] }, Type::I1)
    }

    /// A block whose parameter, of type `ty`, is the value of the paths that jump to it.
    pub fn join(&mut self, ty: Type) -> (BlockId, Value) {
        let block = self.body.block();
        let value = self.body.block_param(block, ty);
        (block, value)
    }
}
