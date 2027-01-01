//! The object that a program makes from names with texts: the parameters of a path, a query or a form. Each
//! property reads its texts as an `unknown`, which the validators of its type check, and is made after.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::json_schema::literal_text;
use rtc_analysis::subst::open;
use rtc_analysis::text_forms::{TextForms, named_properties, required_names, text_forms};
use rtc_analysis::validated::{Asked, FROM_VALUES, Kind, NATIVES};
use rtc_ir::inst::{FloatCond, IntCond};
use rtc_ir::{BlockId, Op, Signature, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Property, TypeId, well_known};
use rtc_types::numeric::Native;

use crate::alloc::REGION_HEAP;
use crate::building::Made;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::integers::{ir_type, is_unsigned};
use crate::ssa::index;
use crate::types::any_closure;
use crate::validate_gen::pointer;
use crate::validate_gen::{Issue, Walk};
use crate::validate_wide::wide;

/// The greatest `number` that an `i64` and a `u64` hold.
const GREATEST: [f64; 2] = [9_223_372_036_854_774_784.0, 18_446_744_073_709_549_568.0];

/// The natives of `std/web/native.ts` about the names of a type, whose values may be of any type.
const OPERATIONS: [&str; 4] = ["fieldKeys", "fieldValues", FROM_VALUES, "requiredKeys"];

/// Whether `name` is one of the natives about a type and its values.
pub(crate) fn is_about_a_type(name: &str) -> bool {
    NATIVES.contains(&name) || OPERATIONS.contains(&name)
}

/// What `std/` gives to read texts.
#[derive(Clone, Copy)]
struct Reader {
    /// The text of a name, the array of its texts, or `undefined`.
    texts: Value,
    /// The `number` of a text, or `null`.
    number: Value,
    /// The integer of a text, or `null`, with the bits of its type: negative without a sign.
    whole: Value,
    /// The function that runs a refinement of the program.
    refine: Value,
}

/// A property with its texts and with what they are.
struct Read<'p> {
    property: &'p Property,
    raw: Value,
    value: Value,
}

impl ModuleCx<'_> {
    /// The forms of the texts of a `ty`: none when no text gives one, and then its validator finds every text wrong.
    fn text_forms(&self, ty: TypeId) -> TextForms {
        let types = &mut *self.shared.types.borrow_mut();
        let none = TextForms { scalars: Vec::new(), list: None, takes_none: false };
        text_forms(self.program(), types, ty).unwrap_or(none)
    }
}

/// The bits of an integer type, negative without a sign.
fn bits(native: Native) -> i64 {
    let bits = i64::from(ir_type(native).int_bits().unwrap_or(i64::BITS));
    if is_unsigned(native) { -bits } else { bits }
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `fieldKeys` or of `requiredKeys` for `ty`: an array with the names.
    pub fn keys_of(&mut self, ty: TypeId, only_required: bool) -> Value {
        let names = {
            let types = &mut *self.cx.shared.types.borrow_mut();
            if only_required {
                required_names(self.cx.program(), types, ty)
            } else {
                named_properties(self.cx.program(), types, ty).into_iter().map(|property| property.name).collect()
            }
        };
        let names: Vec<Value> = names.iter().map(|name| self.string(name)).collect();
        self.list_of(&names)
    }

    /// The call at `span` of `fieldValues` for `ty`: an array with what each property of `object` has, and the digits
    /// of an integer of 64 bits.
    pub fn values_of(&mut self, ty: TypeId, object: Value, span: Span) -> Lower<Value> {
        let properties = named_properties(self.cx.program(), &mut self.cx.shared.types.borrow_mut(), ty);
        let receivers = self.cx.type_members(ty);
        let object = self.convert(object, &Type::Ptr, span)?;
        let unknown = self.cx.unknown();
        let length = self.int(Type::I64, i64::from(index(properties.len())));
        // The list has the values themselves, so it lives where the analysis says.
        let region = match self.cx.region_of(AllocationKind::Native, span)? {
            Decision::Stack => Decision::Arena,
            other => other,
        };
        let values = self.new_array(&unknown, length, region);
        for property in &properties {
            let value = self.read_property(object, &receivers, &property.name, span)?;
            let value = self.as_unknown_or_digits(value, &unknown, span)?;
            self.push(values, value);
        }
        Ok(values)
    }

    fn as_unknown_or_digits(&mut self, value: Value, unknown: &Type, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) => {
                self.per_member(value, unknown, |f, inner, _| f.as_unknown_or_digits(inner, unknown, span).map(Some))
            }
            Type::I64 | Type::U64 => {
                let text = self.text_of_native(value, REGION_HEAP);
                self.convert(text, unknown, span)
            }
            _ => self.convert(value, unknown, span),
        }
    }

    /// The call at `span` of `fromValues` for `ty`: an object with what the function `value` gives for each name.
    pub fn object_of_values(&mut self, ty: TypeId, value: Value, span: Span) -> Lower<Value> {
        let (ty, properties) = {
            let types = &mut *self.cx.shared.types.borrow_mut();
            let ty = open(types, ty);
            (ty, named_properties(self.cx.program(), types, ty))
        };
        let target = self.cx.value_type(ty, span)?;
        let unknown = self.cx.unknown();
        let shape = self.cx.shapes().validated.get(&ty).copied();
        let made = shape.map(|shape| Made { shape, properties: properties.clone() });
        let building = self.build_in(made, Decision::Heap, span)?;
        for property in &properties {
            let key = self.string(&property.name);
            let given = self.call_op(Op::CallIndirect { closure: value, args: vec![key] }, unknown.clone());
            let (there, missing, next) = (self.body.block(), self.body.block(), self.body.block());
            let is_missing = self.holds(given, |member| *member == Type::Undefined);
            self.body.branch(is_missing, missing, there);
            self.body.go_to(missing);
            let held = self.cx.value_type(property.ty, span)?;
            if property.optional {
                self.body.jump(next);
            } else if self.cx.members(&held).contains(&Type::Undefined) {
                let none = self.undefined();
                self.put(&building, &property.name, none, span)?;
                self.body.jump(next);
            } else {
                self.fail_cast(property.ty, &held);
            }
            self.body.go_to(there);
            let given = self.known_value(given, &held, span)?;
            self.put(&building, &property.name, given, span)?;
            self.body.jump(next);
            self.body.go_to(next);
        }
        let object = self.cast(building.object, &Type::Ptr);
        self.convert(object, &target, span)
    }

    /// `value`, an `unknown` that the program knows to be a `ty`. A function has no mark of how it is called nor a
    /// promise of what it gives, and here both were held as the same type.
    fn known_value(&mut self, value: Value, ty: &Type, span: Span) -> Lower<Value> {
        let members = self.cx.members(ty);
        let untold = members.iter().find(|member| matches!(member, Type::Closure(_) | Type::Promise(_)));
        let Some(untold) = untold.filter(|_| !self.cx.is_unknown(ty)) else {
            return self.convert(value, ty, span);
        };
        let kept = if matches!(untold, Type::Promise(_)) { Type::Ptr } else { any_closure() };
        let (join, out) = self.join(ty.clone());
        let (there, other) = (self.body.block(), self.body.block());
        let is_it = self.holds(value, |member| *member == kept);
        self.body.branch(is_it, there, other);
        self.body.go_to(there);
        let held = self.payload(value, &kept);
        let held = if kept == Type::Ptr {
            let shown = Type::promise(self.cx.unknown());
            let promise = self.cast(held, &shown);
            self.promise_as(promise, untold, span)?
        } else {
            self.cast(held, untold)
        };
        let held = self.convert(held, ty, span)?;
        self.body.jump_with(join, held);
        self.body.go_to(other);
        let rest: Vec<Type> = members.iter().filter(|member| *member != untold).cloned().collect();
        if rest.is_empty() {
            self.is_no("the type of the property");
        } else {
            let rest = self.cx.union(&rest);
            let value = self.convert(value, &rest, span)?;
            let value = self.convert(value, ty, span)?;
            self.body.jump_with(join, value);
        }
        self.body.go_to(join);
        Ok(out)
    }

    /// What texts make of an `object`, such as the parameters of a route without any: an object without properties.
    fn object_of_nothing(&mut self, span: Span) -> Lower<Value> {
        let unknown = self.cx.unknown();
        let (none, one) = (self.int(Type::I64, 0), self.int(Type::I64, 1));
        let names = self.new_array(&Type::Str, none, Decision::Heap);
        let values = self.new_array(&unknown, none, Decision::Heap);
        let made = self.new_array(&unknown, one, Decision::Heap);
        let lists = [names, values, made].map(|list| self.cast(list, &Type::Ptr));
        self.call_runtime("rt_json_object", lists.to_vec());
        let object = self.element(made, none, &unknown);
        let object = self.payload(object, &Type::Ptr);
        let result = self.cx.union(&[Type::Ptr, Type::Null]);
        self.convert(object, &result, span)
    }

    /// The call of `fromTexts` for `ty`: the object, or `null` when it noted some issue.
    pub fn object_from(&mut self, ty: TypeId, args: [Value; 5], span: Span) -> Lower<Value> {
        if open(&mut self.cx.shared.types.borrow_mut(), ty) == well_known::NON_PRIMITIVE {
            return self.object_of_nothing(span);
        }
        let asked = self.cx.asked_of_texts(ty, span)?;
        let target = self.cx.value_type(asked.ty, span)?;
        let result = self.cx.union(&[target, Type::Null]);
        let Kind::Object(properties) = &asked.kind else {
            // Names with texts are always an object.
            let [value, path, message] = [(); 3].map(|()| self.string(""));
            let unknown = self.cx.unknown();
            let value = self.convert(value, &unknown, span)?;
            self.note((args[3], path), Issue { code: "type", expected: "object", value }, message)?;
            let null = self.body.emit(Op::Null, Type::Null);
            return self.convert(null, &result, span);
        };
        let short = self.cx.short_name(asked.ty);
        let function = format!("{}#@texts.{short}", self.cx.out.name);
        if self.cx.made.insert(function.clone()) {
            let signature = Signature::new(args.iter().map(|arg| self.ty(*arg)).collect(), result.clone());
            emit(self.cx, function.clone(), span, &signature, None, |f, params| {
                let reader = Reader { texts: params[0], number: params[1], whole: params[2], refine: params[4] };
                f.object_of_texts(&asked, properties, reader, params[3], span)
            })?;
        }
        Ok(self.call_op(Op::Call { function, args: args.to_vec() }, result))
    }

    fn object_of_texts(
        &mut self,
        asked: &Asked,
        properties: &[Property],
        reader: Reader,
        issues: Value,
        span: Span,
    ) -> Lower<()> {
        let result = self.cx.value_type(asked.ty, span)?;
        let result = self.cx.union(&[result, Type::Null]);
        let depth = self.int(Type::I64, 1);
        let unknown = self.cx.unknown();
        let mut read = Vec::new();
        for property in properties {
            let forms = self.cx.text_forms(property.ty);
            let key = self.string(&property.name);
            let raw = self.call_op(Op::CallIndirect { closure: reader.texts, args: vec![key] }, unknown.clone());
            let is_optional = property.optional || forms.takes_none;
            let value = self.read_texts(raw, &forms, is_optional, reader, span)?;
            let path = self.string(&pointer(&property.name));
            let walk = Walk { notes: Some((issues, path)), depth, refine: Some(reader.refine), work: None };
            self.check_property(value, property, walk, span)?;
            read.push(Read { property, raw, value });
        }
        self.return_null_with(issues, &result, span)?;
        let object = self.build_read(asked.ty, &read, reader, span)?;
        if !asked.refinements.custom.is_empty() {
            let whole = self.convert(object, &unknown, span)?;
            let path = self.string("");
            let walk = Walk { notes: Some((issues, path)), depth, refine: Some(reader.refine), work: None };
            for name in &asked.refinements.custom {
                self.check_custom(whole, name, (walk, None), None)?;
            }
            self.return_null_with(issues, &result, span)?;
        }
        let object = self.convert(object, &result, span)?;
        self.body.end(Op::Return(Some(object)));
        Ok(())
    }

    /// Returns `null` when there is something in `issues`.
    fn return_null_with(&mut self, issues: Value, result: &Type, span: Span) -> Lower<()> {
        let (found, none) = (self.length(issues), self.int(Type::I64, 0));
        let is_clean = self.compare(IntCond::Eq, found, none);
        let (clean, wrong) = (self.body.block(), self.body.block());
        self.body.branch(is_clean, clean, wrong);
        self.body.go_to(wrong);
        let null = self.body.emit(Op::Null, Type::Null);
        let null = self.convert(null, result, span)?;
        self.body.end(Op::Return(Some(null)));
        self.body.go_to(clean);
        Ok(())
    }

    fn build_read(&mut self, ty: TypeId, read: &[Read<'_>], reader: Reader, span: Span) -> Lower<Value> {
        let shape = self.cx.shapes().validated.get(&ty).copied();
        let all = self.cx.shared.types.borrow().declared_properties(ty);
        let building = self.build_in(shape.map(|shape| Made { shape, properties: all }), Decision::Heap, span)?;
        for Read { property, raw, value } in read {
            let next = self.body.block();
            if property.optional {
                let there = self.body.block();
                let is_missing = self.holds(*value, |member| *member == Type::Undefined);
                self.body.branch(is_missing, next, there);
                self.body.go_to(there);
            }
            let made = self.made_of_text(*raw, *value, property.ty, reader, span)?;
            self.put(&building, &property.name, made, span)?;
            self.body.jump(next);
            self.body.go_to(next);
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// What `raw`, the texts of a name, is with one of `forms`, as an `unknown`. Texts that have none stay as they are,
    /// and the validator says what is wrong with them.
    fn read_texts(
        &mut self,
        raw: Value,
        forms: &TextForms,
        is_optional: bool,
        reader: Reader,
        span: Span,
    ) -> Lower<Value> {
        let takes_any = forms.scalars.iter().any(|one| one.kind == Kind::Text);
        if takes_any && forms.scalars.len() == 1 && forms.list.is_none() {
            return Ok(raw);
        }
        let unknown = self.cx.unknown();
        let (join, out) = self.join(unknown.clone());
        let (one, other) = (self.body.block(), self.body.block());
        let is_text = self.holds(raw, |member| *member == Type::Str);
        self.body.branch(is_text, one, other);
        self.body.go_to(one);
        let text = self.payload(raw, &Type::Str);
        for form in forms.scalars.iter().filter(|form| form.kind != Kind::Text) {
            self.read_scalar((raw, text), &form.kind, (reader, join), span)?;
        }
        let element = forms.list.map(|element| self.cx.text_forms(element));
        let kept = match &element {
            Some(element) if !takes_any => {
                let value = self.read_texts(raw, element, false, reader, span)?;
                let list = self.single_list(value);
                self.convert(list, &unknown, span)?
            }
            _ => raw,
        };
        self.body.jump_with(join, kept);
        self.body.go_to(other);
        let kept = match &element {
            Some(element) => self.read_list(raw, element, is_optional, reader, span)?,
            None => raw,
        };
        self.body.jump_with(join, kept);
        self.body.go_to(join);
        Ok(out)
    }

    /// An array with `value`, an `unknown`.
    fn single_list(&mut self, value: Value) -> Value {
        let (unknown, one) = (self.cx.unknown(), self.int(Type::I64, 1));
        let list = self.new_array(&unknown, one, Decision::Heap);
        self.push(list, value);
        list
    }

    /// The array of what `raw`, several texts or none, are. Without a text, an optional one stays `undefined`.
    fn read_list(
        &mut self,
        raw: Value,
        element: &TextForms,
        is_optional: bool,
        reader: Reader,
        span: Span,
    ) -> Lower<Value> {
        let unknown = self.cx.unknown();
        let (join, out) = self.join(unknown.clone());
        let (several, none) = (self.body.block(), self.body.block());
        let is_list = self.holds(raw, |member| *member == Type::Ptr);
        self.body.branch(is_list, several, none);
        self.body.go_to(none);
        let kept = if is_optional {
            raw
        } else {
            let zero = self.int(Type::I64, 0);
            let empty = self.new_array(&unknown, zero, Decision::Heap);
            self.convert(empty, &unknown, span)?
        };
        self.body.jump_with(join, kept);
        self.body.go_to(several);
        let texts = self.payload(raw, &Type::Ptr);
        let texts = self.unknown_list(texts);
        let length = self.length(texts);
        let list = self.new_array(&unknown, length, Decision::Heap);
        self.each_below(length, |f, at| {
            let text = f.element(texts, at, &unknown);
            let value = f.read_texts(text, element, false, reader, span)?;
            f.push(list, value);
            Ok(())
        })?;
        let list = self.convert(list, &unknown, span)?;
        self.body.jump_with(join, list);
        self.body.go_to(join);
        Ok(out)
    }

    /// Goes to `join` with the value of `kind` that `text` is. The code goes on when it is none.
    fn read_scalar(
        &mut self,
        (raw, text): (Value, Value),
        kind: &Kind,
        (reader, join): (Reader, BlockId),
        span: Span,
    ) -> Lower<()> {
        match kind {
            Kind::Native(native) if native.is_integer() => {
                let next = self.body.block();
                let long = self.whole_or(text, *native, reader, next);
                let number = self.near(long, *native);
                self.read_as(number, (join, next), span)
            }
            Kind::Number | Kind::Native(_) => {
                let result = self.cx.union(&[Type::F64, Type::Null]);
                let found = self.call_op(Op::CallIndirect { closure: reader.number, args: vec![text] }, result);
                let (yes, next) = (self.body.block(), self.body.block());
                let is_one = self.holds(found, |member| *member == Type::F64);
                self.body.branch(is_one, yes, next);
                self.body.go_to(yes);
                let number = self.payload(found, &Type::F64);
                self.read_as(number, (join, next), span)
            }
            Kind::Boolean => {
                for value in [true, false] {
                    self.read_scalar((raw, text), &Kind::BooleanLiteral(value), (reader, join), span)?;
                }
                Ok(())
            }
            literal => {
                let written = match literal {
                    Kind::TextLiteral(text) => text.clone(),
                    other => literal_text(other),
                };
                let known = self.string(&written);
                let is_it = self.strict_equal(text, known, span)?;
                let (yes, next) = (self.body.block(), self.body.block());
                self.body.branch(is_it, yes, next);
                self.body.go_to(yes);
                let value = self.only_value(literal);
                self.read_as(value, (join, next), span)
            }
        }
    }

    fn read_as(&mut self, value: Value, (join, next): (BlockId, BlockId), span: Span) -> Lower<()> {
        let unknown = self.cx.unknown();
        let value = self.convert(value, &unknown, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(next);
        Ok(())
    }

    /// The integer of type `native` that `text` is. Goes to `next` when it is none.
    fn whole_or(&mut self, text: Value, native: Native, reader: Reader, next: BlockId) -> Value {
        let width = self.int(Type::I32, bits(native));
        let result = self.cx.union(&[Type::I64, Type::Null]);
        let found = self.call_op(Op::CallIndirect { closure: reader.whole, args: vec![text, width] }, result);
        let yes = self.body.block();
        let is_one = self.holds(found, |member| *member == Type::I64);
        self.body.branch(is_one, yes, next);
        self.body.go_to(yes);
        let long = self.payload(found, &Type::I64);
        self.low_integer(long, &ir_type(native))
    }

    /// The `number` nearest to `integer` that its type holds: the greatest integers of 64 bits round to one more.
    fn near(&mut self, integer: Value, native: Native) -> Value {
        let number = self.as_float(integer);
        if !matches!(native, Native::I64 | Native::U64) {
            return number;
        }
        let greatest = self.number(GREATEST[usize::from(is_unsigned(native))]);
        let (join, out) = self.join(Type::F64);
        let past = self.body.block();
        let is_past = self.float(FloatCond::Gt, number, greatest);
        let fits = self.body.block();
        self.body.branch(is_past, past, fits);
        self.body.go_to(past);
        self.body.jump_with(join, greatest);
        self.body.go_to(fits);
        self.body.jump_with(join, number);
        self.body.go_to(join);
        out
    }

    /// The `ty` that `value` is, once its validator found it right. An integer of 64 bits comes from `raw`, its texts,
    /// with every digit.
    fn made_of_text(&mut self, raw: Value, value: Value, ty: TypeId, reader: Reader, span: Span) -> Lower<Value> {
        let forms = self.cx.text_forms(ty);
        let long_forms: Vec<&Asked> = forms.scalars.iter().filter(|one| wide(one).is_some()).collect();
        let long_list = match forms.list {
            Some(element) => {
                self.cx.text_forms(element).scalars.iter().any(|one| wide(one).is_some()).then_some(element)
            }
            None => None,
        };
        if long_forms.is_empty() && long_list.is_none() {
            return self.made_of(value, ty, Some(reader.refine), span);
        }
        let target = self.cx.value_type(ty, span)?;
        let (join, out) = self.join(target.clone());
        if let Some(element) = long_list {
            let (list, single) = (self.body.block(), self.body.block());
            let is_list = self.holds(value, |member| *member == Type::Ptr);
            self.body.branch(is_list, list, single);
            self.body.go_to(list);
            let made = self.made_list_of_texts(raw, value, element, reader, span)?;
            let made = self.convert(made, &target, span)?;
            self.body.jump_with(join, made);
            self.body.go_to(single);
        }
        for one in long_forms {
            let Kind::Native(native) = one.kind else { continue };
            let (text, next) = (self.body.block(), self.body.block());
            let is_text = self.holds(raw, |member| *member == Type::Str);
            self.body.branch(is_text, text, next);
            self.body.go_to(text);
            let depth = self.int(Type::I64, 1);
            let walk = Walk { notes: None, depth, refine: Some(reader.refine), work: None };
            let (is_right, right) = (self.is_valid(value, one.ty, walk, span)?, self.body.block());
            self.body.branch(is_right, right, next);
            self.body.go_to(right);
            let text = self.payload(raw, &Type::Str);
            let integer = self.whole_or(text, native, reader, next);
            let made = self.convert(integer, &target, span)?;
            self.body.jump_with(join, made);
            self.body.go_to(next);
        }
        let made = self.made_of(value, ty, Some(reader.refine), span)?;
        let made = self.convert(made, &target, span)?;
        self.body.jump_with(join, made);
        self.body.go_to(join);
        Ok(out)
    }

    /// The array of integers of 64 bits that the texts of `raw` are, one for each element of `value`.
    fn made_list_of_texts(
        &mut self,
        raw: Value,
        value: Value,
        element: TypeId,
        reader: Reader,
        span: Span,
    ) -> Lower<Value> {
        let unknown = self.cx.unknown();
        let (join, texts) = self.join(Type::array(unknown.clone()));
        let (several, one) = (self.body.block(), self.body.block());
        let is_list = self.holds(raw, |member| *member == Type::Ptr);
        self.body.branch(is_list, several, one);
        self.body.go_to(several);
        let object = self.payload(raw, &Type::Ptr);
        let given = self.unknown_list(object);
        self.body.jump_with(join, given);
        self.body.go_to(one);
        let single = self.single_list(raw);
        self.body.jump_with(join, single);
        self.body.go_to(join);
        let object = self.payload(value, &Type::Ptr);
        let values = self.unknown_list(object);
        let length = self.length(values);
        let held = self.cx.value_type(element, span)?;
        let made = self.new_array(&held, length, Decision::Heap);
        self.each_below(length, |f, at| {
            let (text, value) = (f.element(texts, at, &unknown), f.element(values, at, &unknown));
            let one = f.made_of_text(text, value, element, reader, span)?;
            let one = f.fitted(one, &held, span)?;
            f.push(made, one);
            Ok(())
        })?;
        Ok(made)
    }
}
