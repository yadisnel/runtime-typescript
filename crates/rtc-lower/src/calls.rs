//! Calls: of a declared function, of a closure and of a member, with rest parameters and spread arguments.

use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::natives::{SHIMS, TOLD};
use rtc_analysis::rows;
use rtc_analysis::validated::takes_type;
use rtc_ir::inst::{ConvertOp, IntCond};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{CallExpr, Callee, Expr, ExprOrSpread, MemberExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::well_known;
use rtc_types::ir::SymbolId;

use crate::alloc::REGION_HEAP;
use crate::assign::{Reference, written_name};
use crate::awaits::OUTSIDE;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;
use crate::integers::is_number;
use crate::math::{CONVERSIONS, OPERATIONS};
use crate::records::RECORDS;
use crate::runtime;
use crate::validate_texts::is_about_a_type;

/// The arguments a call writes.
#[derive(Clone, Copy)]
pub(crate) struct Arguments<'s> {
    pub args: &'s [ExprOrSpread],
    pub span: Span,
    /// Whether `call`, `apply` or `bind` passes them, native functions to the analysis: what they get is on the heap.
    pub by_native: bool,
    /// The array of the texts of a tagged template, which goes before `args`.
    pub texts: Option<Value>,
}

impl FunctionCx<'_, '_> {
    pub fn call(&mut self, expr: &Expr, call: &CallExpr) -> Lower<Value> {
        let arguments = Arguments { args: &call.args, span: call.span, by_native: false, texts: None };
        let callee = match &call.callee {
            Callee::Expr(callee) => callee,
            Callee::Super(_) => return self.super_constructor(&arguments),
            Callee::Import(_) => return self.fail(call.span, "this kind of call"),
        };
        let callee = bare(callee);
        if let Some(value) = self.comptime(expr, call)? {
            return Ok(value);
        }
        if let Some(class) = self.class_value(callee)? {
            return self.object_of(class, &arguments);
        }
        if let Some(tag) = self.object_tag(call)? {
            return Ok(tag);
        }
        if let Some(value) = self.fused(call)? {
            return Ok(value);
        }
        self.call_with(expr, callee, &arguments)
    }

    /// The call `expr` of what `callee` gives.
    pub fn call_with(&mut self, expr: &Expr, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Value> {
        if let Some(schema) = self.built_schema(callee, arguments)? {
            return Ok(schema);
        }
        let schema = self.described_schema(callee, arguments)?;
        let arguments = &Arguments { args: schema.as_deref().unwrap_or(arguments.args), ..*arguments };
        let value = if let Some(symbol) = self.cx.named(callee).filter(|s| self.cx.is_function(*s)) {
            match self.call_of_format(symbol, arguments)? {
                Some(value) => value,
                None => self.call_declared(symbol, None, callee, arguments)?,
            }
        } else if let Some((symbol, function)) =
            self.cx.named(callee).and_then(|symbol| Some((symbol, self.cx.generic_function(symbol)?)))
        {
            let through = self.cx.chosen(callee, arguments.span);
            let closure = self.generic_value(symbol, function, through.as_ref(), arguments.span)?;
            self.call_value(closure, callee, arguments)?
        } else if let Some(name) = self.cx.runtime_name(callee) {
            if name.starts_with(SHIMS) {
                self.call_of_shim(&name, callee, arguments)?
            } else {
                self.call_of_runtime(&name, arguments)?
            }
        } else if let Expr::SuperProp(prop) = callee {
            let through = self.cx.chosen(callee, arguments.span);
            self.call_super(prop, through.as_ref(), arguments)?
        } else if let (Expr::Member(member), None) = (callee, self.cx.named(callee)) {
            self.call_of_member(member, callee, arguments)?
        } else {
            let closure = self.expr(callee)?;
            self.call_value(closure, callee, arguments)?
        };
        self.keep_told(callee, arguments, value)?;
        let to = self.checked(expr)?;
        if to == well_known::NEVER {
            // The value stands for one of any type: the code it goes to does not run.
            let value = self.never(Type::Undefined);
            self.body.kill();
            return Ok(value);
        }
        self.of_overload(value, callee, to, arguments.span)
    }

    /// The call of the declared function `symbol` that `callee` names; `first` is the value of an argument before those
    /// of `arguments`.
    pub fn call_declared(
        &mut self,
        symbol: SymbolId,
        first: Option<Value>,
        callee: &Expr,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let given = match self.cx.given_each(arguments.span).as_slice() {
            [given] => given.clone(),
            lists => return self.call_for_each_array((symbol, lists), first, arguments),
        };
        let through = self.cx.chosen(callee, arguments.span);
        let (function, ty) = self.function_called(symbol, (&given, through.as_ref()), callee.span(), arguments.span)?;
        let signature = self.cx.signature_of(ty, callee.span())?;
        let own = signature.without_receiver();
        let program = self.cx.program();
        let is_core = program.is_core(program.symbols[symbol].file);
        let args = self.args_after(first, arguments, (self.cx.has_rest(ty), is_core), &own.params)?;
        let args = self.after_receiver(None, &signature, args, arguments.span)?;
        Ok(self.call_op(Op::Call { function, args }, signature.ret))
    }

    /// The call of `name`, a function that a module of the toolchain declares without a body.
    fn call_of_runtime(&mut self, name: &str, arguments: &Arguments<'_>) -> Lower<Value> {
        if let Some(value) = self.call_of_core(name, arguments)? {
            return Ok(value);
        }
        let function = match name {
            "captureStack" => "rt_error_capture",
            "stackOf" => "rt_error_stack",
            _ => return self.fail(arguments.span, format!("the function `{name}` of the runtime")),
        };
        let args = self.args(arguments, false, &[Type::Ptr])?;
        Ok(self.call_runtime(function, args))
    }

    /// The number that `value` is without its fraction.
    fn without_fraction(&mut self, value: &Expr) -> Lower<Value> {
        let value = self.expr(value)?;
        let whole = self.whole(value);
        Ok(self.as_number(whole))
    }

    /// The call of a function of a `native.ts` that is an operation of the IR; none for any other.
    fn call_of_core(&mut self, name: &str, arguments: &Arguments<'_>) -> Lower<Option<Value>> {
        let span = arguments.span;
        if arguments.texts.is_some() {
            return self.fail(span, "a function of the library as a tag");
        }
        let args = arguments.args.iter().map(|arg| &*arg.expr).collect::<Vec<_>>();
        let value = match (name, args.as_slice()) {
            ("integer", [value]) => self.without_fraction(value)?,
            ("retyped" | TOLD, [value]) => self.of_known_type(name, value, span)?,
            (name, args) if OUTSIDE.contains(&name) => self.outside_work(name, args, span)?,
            ("ffiWait" | "ffiFinish", [job]) => self.about_job(name, job, span)?,
            (name, [_]) if let Some(wait) = wait_named(name) => self.runtime_wait(wait, &args)?,
            ("textOf", [value]) => self.text_of_expr(value, span)?,
            ("localTextOf", args) => self.local_text(args, span)?,
            ("symbolOf", [value]) => self.symbol_of(value, span)?,
            (
                "keysOf" | "valuesOf" | "shownOf" | "isArrayValue" | "isList" | "setFrozen" | "isFrozenValue",
                [value],
            ) => self.about_properties(name, value, span)?,
            ("toJsonText" | "toJsonValue" | "propertyOf", _) => self.about_json(name, &args, span)?,
            ("packed", args) => self.about_packing(args, span)?,
            (name, args) if RECORDS.contains(&name) => self.about_record(name, args, span)?,
            (name, args) if takes_type(name) || is_about_a_type(name) => self.about_type(name, args, span)?,
            (name, args) if rows::NATIVES.contains(&name) => self.about_row(name, args, span)?,
            ("hashOf", [value, secret @ ..]) => self.hash_call(value, secret.first().copied(), span)?,
            ("keyOf" | "toNumber", [value]) => self.converted_value(name, value, span)?,
            ("listedLength" | "listedAt", [source, ..]) => self.listed_part(source, args.get(1).copied(), span)?,
            ("keyHash" | "isSameKey", args) => self.about_key(name, args, span)?,
            ("naturalOrder", args) => self.natural_order(args, span)?,
            ("flatInto", [target, value, depth]) => self.flattened([target, value, depth], span)?,
            (
                "pendingPromise" | "fulfilPromise" | "rejectPromise" | "promiseOf" | "adoptPromise" | "followersOf"
                | "forward" | "detached" | "listOf",
                args,
            ) => self.of_promises(name, args, span)?,
            _ if OPERATIONS.contains(&name) => self.operation(name, &args, span)?,
            _ if CONVERSIONS.contains(&name) => self.conversion(name, &args, span)?,
            _ if crate::weak::OPERATIONS.contains(&name) => self.weak_operation(name, &args, span)?,
            _ if crate::num_intrinsics::OPERATIONS.contains(&name) => self.num_operation(name, &args, span)?,
            _ if crate::lists::OPERATIONS.contains(&name) => self.list_operation(name, &args, span)?,
            _ if crate::shared_bytes::OPERATIONS.contains(&name) => self.shared_bytes_operation(name, &args, span)?,
            _ => match self.over_bytes(name, &args, span)? {
                Some(value) => value,
                None => return self.native_function(name, &args, span),
            },
        };
        Ok(Some(value))
    }

    /// The call `flatInto(target, value, depth)` at `span`.
    fn flattened(&mut self, [target, value, depth]: [&Expr; 3], span: Span) -> Lower<Value> {
        let target = self.expr(target)?;
        let value = self.expr(value)?;
        let depth = self.expr(depth)?;
        let depth = self.whole(depth);
        self.flat_into(target, value, depth, span)?;
        Ok(self.undefined())
    }

    /// The call `name(value)` at `span` of a function that gives the number or the key of a value.
    fn converted_value(&mut self, name: &str, value: &Expr, span: Span) -> Lower<Value> {
        let types = self.cx.given(span);
        let value = self.expr(value)?;
        match name {
            "keyOf" => Ok(self.map_key(value)),
            _ => self.number_of(value, &types, span),
        }
    }

    /// The call `name(value)` at `span` of a function that gives a value as another type.
    fn of_known_type(&mut self, name: &str, value: &Expr, span: Span) -> Lower<Value> {
        let value = self.expr(value)?;
        if name == TOLD { self.accepted_by_guard(value, span) } else { self.retyped(value, span) }
    }

    /// The call `retyped(value)` at `span`: the value as the type the call gives.
    pub fn retyped(&mut self, value: Value, span: Span) -> Lower<Value> {
        let target = self.cx.given(span).get(1).copied();
        let target = target.map(|ty| self.cx.value_type(ty, span)).transpose()?;
        let target = target.unwrap_or_else(|| self.ty(value));
        // Between two integers of a width, the same bits.
        let source = self.ty(value);
        let bits = source.int_bits().filter(|_| is_number(&source) && is_number(&target));
        if bits.is_some() && bits == target.int_bits() {
            return Ok(self.widened(value, &target));
        }
        // A value of no type that the target takes is on a path that nothing takes.
        let source = self.cx.members(&self.ty(value));
        if !source.iter().any(|member| self.cx.fits(member, &target)) {
            return Ok(self.unforeseen_value(&target));
        }
        self.convert_narrowed(value, &target, span)
    }

    /// The call of a runtime function: its numbers are the whole part of what it is given, and its last argument is
    /// the region of what it makes.
    fn native_function(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Option<Value>> {
        let Some((function, params)) = runtime::native(name) else { return Ok(None) };
        let mut values = Vec::new();
        for (arg, param) in args.iter().zip(params) {
            let value = self.expr(arg)?;
            values.push(match (self.ty(value), param) {
                (Type::F64, Type::I64 | Type::I32) => {
                    self.body.emit(Op::Convert { op: ConvertOp::Ftosi, ty: param.clone(), arg: value }, param.clone())
                }
                (Type::I1, Type::I8) => {
                    self.body.emit(Op::Convert { op: ConvertOp::Uext, ty: Type::I8, arg: value }, Type::I8)
                }
                (Type::Array(_), Type::Ptr) => {
                    self.body.emit(Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: value }, Type::Ptr)
                }
                (ty, param) if ty == *param => value,
                (Type::Union(_), Type::Ptr) => self.convert(value, param, arg.span())?,
                // A native integer where the function takes a `number`.
                (ty, param) if is_wider(param, &ty) => self.widened(value, param),
                (ty, _) => return self.fail(arg.span(), format!("a value of type {ty} for the runtime")),
            });
        }
        if values.len() < params.len() {
            let region = self.made_region(span)?;
            values.push(self.int(Type::I8, region));
        }
        if crate::shared_bytes::WRITERS.contains(&function) && self.cx.program().is_core(self.cx.file) {
            self.check_writable(values[0]);
        }
        let given = self.call_runtime(function, values);
        let value = match self.ty(given) {
            Type::I64 | Type::I32 if !runtime::gives_integers(function) => self.as_number(given),
            Type::I8 => {
                let zero = self.int(Type::I8, 0);
                self.compare(IntCond::Ne, given, zero)
            }
            // A `Handle`: bytes of the heap that only the library has.
            Type::Ptr if function == "rt_call_bytes" => given,
            // An array, whose type only the program knows; the call tells that of a match.
            Type::Ptr => {
                let ty = match self.cx.given(span).first().copied() {
                    Some(told) => self.cx.value_type(told, span)?,
                    None if runtime::gives_numbers(function) => Type::array(Type::F64),
                    None => Type::array(Type::Str),
                };
                self.body.emit(Op::Convert { op: ConvertOp::Cast, ty: ty.clone(), arg: given }, ty)
            }
            _ => given,
        };
        Ok(Some(value))
    }

    /// The call of `member`, a static method of a class or a member of a value.
    fn call_of_member(&mut self, member: &MemberExpr, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Value> {
        if let Some(value) = self.call_on_class(member, arguments)? {
            return Ok(value);
        }
        if let Some(class) = self.class_with_statics(&member.obj)? {
            let through = self.cx.chosen(callee, arguments.span);
            return self.per_name(member, |f, name| {
                if let Some(value) = f.known_duration(class, name, arguments)? {
                    return Ok(value);
                }
                let method = Member { called: through.as_ref(), ..Member::method(name) };
                if let Some(value) = f.call_static(class, class.class, method, arguments)? {
                    return Ok(value);
                }
                let closure = f.read_static(class, name, member.span)?;
                f.only_as_read(closure, member.span)?;
                let closure = f.present(closure, member.span)?;
                let this = match f.ty(closure) {
                    Type::Closure(signature) if signature.receiver => Some(f.constructor_value(class, member.span)?),
                    _ => None,
                };
                f.call_value_on(this, closure, callee, arguments)
            });
        }
        let object = self.receiver(&member.obj)?;
        self.call_member(member, object, callee, arguments, |_, callee| Ok(callee))
    }

    /// The call of the member of `object` that `callee` names; `ready` checks a function kept in a field before the
    /// arguments are evaluated.
    pub fn call_member(
        &mut self,
        member: &MemberExpr,
        object: Value,
        callee: &Expr,
        arguments: &Arguments<'_>,
        ready: impl Fn(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        let ready = |f: &mut Self, value| {
            f.only_as_read(value, member.span)?;
            ready(f, value)
        };
        let name = written_name(&member.prop);
        if let Some(name) = &name
            && let Some(value) = self.call_by_kind((member, name), object, callee, arguments, &ready)?
        {
            return Ok(value);
        }
        if let (Type::Array(element), Some(name)) = (self.ty(object), &name)
            && name.parse::<f64>().is_err()
        {
            return self.array_method(object, &element, name, arguments);
        }
        if name.as_deref() == Some("toString")
            && arguments.args.is_empty()
            && let Some(text) = self.text_of_function(member, object, callee, arguments)?
        {
            return Ok(text);
        }
        if let Type::Closure(_) = self.ty(object)
            && let Some(value) = self.function_method(member, object, arguments)?
        {
            return Ok(value);
        }
        match self.member_reference(member, object)? {
            Reference::Keyed { key, keys, places } => self.choose((key, &keys), member.span, |f, position| {
                f.call_place(&places[position], member.span, callee, arguments, &ready)
            }),
            place => self.call_place(&place, member.span, callee, arguments, &ready),
        }
    }

    /// `object.toString()` of a function, or of a value that may be one; none for any other.
    fn text_of_function(
        &mut self,
        member: &MemberExpr,
        object: Value,
        callee: &Expr,
        arguments: &Arguments<'_>,
    ) -> Lower<Option<Value>> {
        let ty = self.ty(object);
        if matches!(ty, Type::Closure(_)) {
            return self.text_of(object, &[], REGION_HEAP, member.span).map(Some);
        }
        if !matches!(ty, Type::Union(_)) || !self.cx.members(&ty).iter().any(|m| matches!(m, Type::Closure(_))) {
            return Ok(None);
        }
        let types = self.cx.type_members(self.checked(&member.obj)?);
        let text = self.per_member(object, &Type::Str, |f, inner, member_type| {
            if f.cx.is_list(member_type) {
                return f.text_of(inner, &types, REGION_HEAP, member.span).map(Some);
            }
            f.call_member(member, inner, callee, arguments, |_, callee| Ok(callee)).map(Some)
        })?;
        Ok(Some(text))
    }

    /// The call of the function in `place`, a member.
    pub fn call_place(
        &mut self,
        place: &Reference,
        span: Span,
        callee: &Expr,
        arguments: &Arguments<'_>,
        ready: &dyn Fn(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        let mut this = None;
        if let Reference::Property { object, receivers, name } = place {
            this = Some(*object);
            if arguments.args.is_empty() && self.is_inherited_text(*object, (receivers, name), span)? {
                // The one that every object has.
                if !self.may_be_list(*object, receivers) {
                    return self.text_by_method(*object, (receivers, name), &[], span);
                }
                return self.as_list_or(
                    *object,
                    (&Type::Str, span),
                    |f, list| {
                        let region = f.string_region(arguments.span)?;
                        f.text_of_list(list, region, span)
                    },
                    |f| f.text_by_method(*object, (receivers, name), &[], span),
                );
            }
            self.ask_owner(*object, (receivers, name, span))?;
            let holders = self.holders(*object, receivers, Member::method(name));
            // Without classes nor others the program makes no such object, and nothing runs the call.
            if !holders.classes.is_empty() || !holders.others {
                return self.call_method((*object, receivers, name), &holders, callee, arguments, ready);
            }
        }
        let value = self.load(place, span)?;
        let value = ready(self, value)?;
        let value = self.present(value, span)?;
        self.call_value_on(this, value, callee, arguments)
    }

    /// The call of `closure`, the value of `callee`.
    pub fn call_value(&mut self, closure: Value, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Value> {
        self.call_value_on(None, closure, callee, arguments)
    }

    /// The same, with `this` as its receiver if it declares one.
    pub fn call_value_on(
        &mut self,
        this: Option<Value>,
        closure: Value,
        callee: &Expr,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let Type::Closure(signature) = self.ty(closure) else {
            return self.fail(callee.span(), "a call of this value");
        };
        let args = self.args_of_closure(arguments, &signature)?;
        let args = self.after_receiver(this, &signature, args, arguments.span)?;
        Ok(self.call_op(Op::CallIndirect { closure, args }, signature.ret.clone()))
    }

    pub fn array_method(
        &mut self,
        array: Value,
        element: &Type,
        name: &str,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        if name != "push" {
            return self.fail(arguments.span, format!("the method `{name}` of an array"));
        }
        let mut values = Vec::new();
        for arg in arguments.args.iter().flat_map(spread_elements) {
            let value = self.expr(&arg.expr)?;
            if arg.spread.is_none() {
                values.push((value, None));
                continue;
            }
            // The array may be the one spread, so its elements are read before it grows.
            let (types, none) = ([self.checked(&arg.expr)?], self.int(Type::I64, 0));
            let parts = self.new_array(element, none, Region::Both);
            self.append(parts, value, &types, arguments.span)?;
            values.push((parts, Some(types)));
        }
        for (value, types) in values {
            if let Some(types) = types {
                self.append(array, value, &types, arguments.span)?;
            } else {
                let value = self.fitted(value, element, arguments.span)?;
                self.push(array, value);
            }
        }
        let length = self.length(array);
        Ok(self.as_number(length))
    }

    /// The arguments of a call of a function with the parameters `params`, each as its parameter takes it, with
    /// `undefined` for the ones left out and an array for the last one when it is a `rest`.
    pub fn args(&mut self, arguments: &Arguments<'_>, rest: bool, params: &[Type]) -> Lower<Vec<Value>> {
        self.args_after(None, arguments, (rest, false), params)
    }

    /// The same, after `first`, the value of the first argument when the call has it already. `is_core` says whether
    /// the function is one of the language core.
    pub fn args_after(
        &mut self,
        first: Option<Value>,
        arguments: &Arguments<'_>,
        (rest, is_core): (bool, bool),
        params: &[Type],
    ) -> Lower<Vec<Value>> {
        let span = arguments.span;
        let plain = params.len() - usize::from(rest);
        let written: Vec<&ExprOrSpread> = arguments.args.iter().flat_map(spread_elements).collect();
        let mut values: Vec<Value> = first.into_iter().chain(arguments.texts).collect();
        let mut written = written.iter();
        while values.len() < plain
            && let Some(arg) = written.next()
        {
            let value = self.expr(&arg.expr)?;
            if arg.spread.is_some() && written.as_slice().is_empty() && matches!(self.ty(value), Type::Array(_)) {
                return self.args_among(&values, value, (params, plain), arguments);
            }
            values.extend(if arg.spread.is_some() { self.positions(value, arg.expr.span())? } else { vec![value] });
        }
        let rest = written.as_slice();
        // The elements of a tuple that go in the array of the rest parameter.
        let over = values.split_off(plain.min(values.len()));
        while values.len() < plain {
            values.push(self.undefined());
        }
        let mut out = Vec::new();
        for (value, ty) in values.into_iter().zip(params) {
            let value = if is_core { self.as_test(value, ty, span)? } else { value };
            out.push(self.convert(value, ty, span)?);
        }
        if let Some(Type::Array(element)) = params.get(plain) {
            out.push(self.rest_array(over, rest, element, arguments)?);
        } else {
            // No parameter takes them, as the `thisArg` of a function without a `this`: they only run.
            for arg in rest {
                self.expr(&arg.expr)?;
            }
        }
        Ok(out)
    }

    /// The arguments of a call that passes `first` and then the elements of `list`, which are any number: each of the
    /// `plain` parameters takes the one at its place, or `undefined`, and the array of a rest parameter the others.
    fn args_among(
        &mut self,
        first: &[Value],
        list: Value,
        (params, plain): (&[Type], usize),
        arguments: &Arguments<'_>,
    ) -> Lower<Vec<Value>> {
        let span = arguments.span;
        let mut out = Vec::new();
        for (place, ty) in params.iter().enumerate().take(plain) {
            let value = match first.get(place) {
                Some(value) => *value,
                None => self.element_or_none(list, crate::ssa::index(place - first.len()), span)?,
            };
            let value = self.taken(value, ty, true);
            out.push(self.convert(value, ty, span)?);
        }
        if let Some(Type::Array(element)) = params.get(plain) {
            let rest = self.rest_array(Vec::new(), &[], element, arguments)?;
            let passed = i64::from(crate::ssa::index(plain - first.len()));
            let Type::Array(held) = self.ty(list) else { return self.fail(span, "this type of a rest parameter") };
            self.each_index(list, passed, |f, at, _, _| {
                let value = f.element(list, at, &held);
                f.append_taken(rest, value, element, span)
            })?;
            out.push(rest);
        }
        Ok(out)
    }

    /// The array of a rest parameter: `values`, and then those of `rest`.
    fn rest_array(
        &mut self,
        values: Vec<Value>,
        rest: &[&ExprOrSpread],
        element: &Type,
        arguments: &Arguments<'_>,
    ) -> Lower<Value> {
        let span = arguments.span;
        let capacity = self.int(Type::I64, i64::from(crate::ssa::index(values.len() + rest.len())));
        let region = if arguments.by_native { Region::Heap } else { self.cx.region_of(AllocationKind::Array, span)? };
        let array = self.new_array(element, capacity, region);
        self.push_all(array, values, element, span)?;
        for arg in rest {
            let value = self.expr(&arg.expr)?;
            let span = arg.expr.span();
            match self.ty(value) {
                ty if arg.spread.is_some() && self.cx.is_tuple(&ty) => {
                    let values = self.positions(value, span)?;
                    self.push_all(array, values, element, span)?;
                }
                _ if arg.spread.is_some() => {
                    let types = [self.checked(&arg.expr)?];
                    self.append(array, value, &types, span)?;
                }
                _ => self.push_all(array, vec![value], element, span)?,
            }
        }
        Ok(array)
    }

    fn push_all(&mut self, array: Value, values: Vec<Value>, element: &Type, span: Span) -> Lower<()> {
        for value in values {
            let value = self.fitted(value, element, span)?;
            self.push(array, value);
        }
        Ok(())
    }
}

/// The entry point behind a function of a `native.ts` that waits for what comes from outside of the program.
fn wait_named(name: &str) -> Option<&'static str> {
    match name {
        "terminalWait" => Some("rt_terminal_wait"),
        "testWait" => Some("rt_test_wait"),
        "reloadWait" => Some("rt_reload_wait"),
        _ => None,
    }
}

/// The arguments `arg` stands for: `...[a, b]` passes the elements one by one.
fn spread_elements(arg: &ExprOrSpread) -> Vec<&ExprOrSpread> {
    let elements = match bare(&arg.expr) {
        Expr::Array(array) if arg.spread.is_some() => array.elems.iter().map(Option::as_ref).collect(),
        _ => None,
    };
    let plain = elements.filter(|elements: &Vec<&ExprOrSpread>| elements.iter().all(|e| e.spread.is_none()));
    plain.unwrap_or_else(|| vec![arg])
}

/// Whether `param`, of a function of the runtime, has every value of the integer `ty`.
fn is_wider(param: &Type, ty: &Type) -> bool {
    is_number(ty) && ty.int_bits().zip(param.int_bits()).is_some_and(|(bits, wide)| bits < wide)
}
