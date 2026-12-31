//! Closures: a struct with what they capture and a pointer to their code, or the pointer alone when they
//! capture nothing.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::Node;
use rtc_ir::{Block, Field, Function, Inst, Op, Param, Signature, Type, Value};
use rtc_swc::ast::{Expr, FnExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::context::{FunctionCx, Lower, Scope};
use crate::functions::{Environment, Source};
use crate::instances::ADDED;
use crate::overloads::entry_name;
use crate::places::Place;
use crate::ssa::index;
use crate::types::any_closure;

/// The captured variables, each with its place in the environment.
type Places = Vec<(SymbolId, Place)>;

/// What a function that calls another in its place does with the values that go through it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Asks<'s> {
    /// The places of the arguments that it asks whether they are of a type.
    pub params: &'s [(usize, TypeId)],
    /// Whether it gives the truth of the result in place of the result.
    pub truth: bool,
}

impl FunctionCx<'_, '_> {
    /// The closure of a function written inside this one, called `name`, whose checker's type is `ty`.
    pub fn closure(&mut self, name: &str, source: &Source<'_>, ty: TypeId) -> Lower<Value> {
        // An arrow has the `this` of the function around it.
        let this = if self.cx.captures.uses_this(source.span) { self.this_object() } else { None };
        self.closure_on(name, source, ty, (this, self.scope))
    }

    /// The same with the `this` that its code captures, and the class of that `this`.
    pub fn closure_on(
        &mut self,
        name: &str,
        source: &Source<'_>,
        ty: TypeId,
        (this, scope): (Option<Value>, Option<Scope>),
    ) -> Lower<Value> {
        let model = self.cx.shared.model;
        let id = model.function_at(Node::new(self.cx.file, source.span));
        if id.is_some_and(|id| !model.functions[id].type_params.is_empty()) {
            return self.fail(source.span, "a generic function as a value");
        }
        let signature = self.cx.signature_of(ty, source.span)?;
        let captured = self.cx.captures.of(source.span).to_vec();
        let name = self.cx.unique_name(name.to_owned());
        let has_overloads = self.cx.implemented_at(source.span).is_some();
        let name = if has_overloads { entry_name(&name) } else { name };
        let (env, places) = self.environment(&name, &captured, this, source.span)?;
        let environment = Environment {
            ty: env.map_or(Type::Ptr, |env| self.ty(env)),
            seen: None,
            places,
            this: this.map(|_| index(captured.len())),
            scope,
        };
        self.mark_closure(source.span, &name);
        crate::functions::lower(self.cx, name.clone(), source, ty, Some(environment))?;
        let ty = Type::Closure(Box::new(signature));
        Ok(self.body.emit(Op::MakeClosure { function: name, env }, ty))
    }

    /// A function expression. Its own name is a variable only its code sees.
    pub fn function_expr(&mut self, expr: &Expr, function: &FnExpr) -> Lower<Value> {
        let Some(source) = Source::function(&function.function) else {
            return self.fail(expr.span(), "a function without a body");
        };
        let ty = self.checked(expr)?;
        let name = function.ident.as_ref().map_or("@function", |ident| &*ident.sym);
        // The checker gives the name a symbol only where the code can read it.
        let own = function.ident.as_ref().filter(|ident| self.cx.declared(ident).is_ok());
        let symbol = own.map(|ident| self.open(ident)).transpose()?;
        let added = if self.cx.program().is_written(self.cx.file, function.function.span.hi.0) { "" } else { ADDED };
        let value = self.closure(&format!("{}.{added}{name}", self.name), &source, ty)?;
        if let Some(symbol) = symbol {
            self.define(symbol, value, expr.span())?;
        }
        Ok(value)
    }

    /// The struct with the captured variables and `this`, and where the closure finds each one.
    pub fn environment(
        &mut self,
        name: &str,
        captured: &[SymbolId],
        this: Option<Value>,
        span: Span,
    ) -> Lower<(Option<Value>, Places)> {
        if captured.is_empty() && this.is_none() {
            return Ok((None, Vec::new()));
        }
        let (mut fields, mut places, mut values) = (Vec::new(), Vec::new(), Vec::new());
        for (position, &symbol) in captured.iter().enumerate() {
            let value = self.capture(symbol, span)?;
            let field = index(position);
            let place = match self.places.get(&symbol) {
                Some(Place::Cell { late, .. } | Place::CapturedCell { late, .. }) => {
                    Place::CapturedCell { field, late: *late }
                }
                _ => Place::Captured(field),
            };
            places.push((symbol, place));
            let field_name = self.cx.symbol_name(symbol);
            fields.push(Field { name: field_name, ty: self.ty(value), optional: false });
            values.push(value);
        }
        if let Some(this) = this {
            fields.push(Field { name: "this".to_owned(), ty: self.ty(this), optional: false });
            values.push(this);
        }
        let shape = self.cx.shape(&format!("{name}.@env"), fields);
        let region = self.cx.region_of(AllocationKind::Closure, span)?;
        let env = self.alloc(shape, region);
        for (position, value) in values.into_iter().enumerate() {
            self.store_field(env, index(position), value);
        }
        Ok((Some(env), places))
    }

    /// `closure`, a function with the signature `from`, as one with the signature `to`: a function that converts the
    /// arguments, calls it and converts the result. TypeScript lets a function have fewer parameters, wider ones or a
    /// narrower result than the type it is used as.
    pub fn adapted(&mut self, closure: Value, from: &Signature, to: &Signature, span: Span) -> Lower<Value> {
        self.adapted_with((closure, None), from, to, span)
    }

    /// The same for `closure` with the object `properties`, which goes with it.
    pub fn adapted_with(
        &mut self,
        given: (Value, Option<Value>),
        from: &Signature,
        to: &Signature,
        span: Span,
    ) -> Lower<Value> {
        self.adapted_asking(given, (from, to), Asks::default(), span)
    }

    /// `value`, given to a function of the library that takes a `ty`. Where the library asks whether a value passes a
    /// test, as `filter` does, a function that gives no `boolean` becomes the one that gives the truth of its result.
    pub fn as_test(&mut self, value: Value, ty: &Type, span: Span) -> Lower<Value> {
        let Type::Closure(from) = self.ty(value) else { return Ok(value) };
        if from.ret == Type::I1 || self.cx.closure_in(ty).is_none_or(|to| to.ret != Type::I1) {
            return Ok(value);
        }
        let to = Signature { ret: Type::I1, ..Signature::clone(&from) };
        self.adapted_asking((value, None), (&from, &to), Asks { truth: true, ..Asks::default() }, span)
    }

    /// The same as `adapted_with`, for a function that also does what `asks` says.
    pub fn adapted_asking(
        &mut self,
        (closure, properties): (Value, Option<Value>),
        (from, to): (&Signature, &Signature),
        asks: Asks<'_>,
        span: Span,
    ) -> Lower<Value> {
        let ty = self.ty(closure);
        let env = self.cx.adapter_env();
        let key = format!("{} to {} asks {asks:?}", ty, Type::Closure(Box::new(to.clone())));
        let name = if let Some(name) = self.cx.adapters.get(&key) {
            name.clone()
        } else {
            let name = format!("{}#@adapter.{}", self.cx.out.name, self.cx.adapters.len());
            self.cx.adapters.insert(key, name.clone());
            let environment = Environment { ty: env.clone(), seen: None, places: Vec::new(), this: None, scope: None };
            crate::functions::emit(self.cx, name.clone(), span, to, Some(environment), |f, params| {
                let (own, given) = (from.without_receiver(), to.without_receiver());
                let (this, params) = params.split_at(usize::from(to.receiver));
                if f.takes_never(&own, &given) {
                    f.end_unforeseen();
                    return Ok(());
                }
                let inner = f.captured(0);
                let mut inner = f.cast(inner, &ty);
                if let ([this], None) = (this, from.this()) {
                    // A method read as a value takes its object so.
                    inner = f.with_receiver(inner, *this)?;
                }
                f.read_by_member(params);
                for (at, ty) in asks.params {
                    f.only_shape(params[*at], *ty, span)?;
                }
                let given = f.rearranged(params, (&given, &own), span)?;
                let args = f.passed(&given, &own.params, span)?;
                let args = f.after_receiver(this.first().copied(), from, args, span)?;
                let value = f.call_op(Op::CallIndirect { closure: inner, args }, from.ret.clone());
                if asks.truth { f.return_truth(value, span) } else { f.return_adapted(value, &from.ret, span) }
            })?;
            name
        };
        let held = self.cast(closure, &any_closure());
        let object = self.alloc_beside(env, properties.unwrap_or(closure));
        self.store_field(object, 0, held);
        if let Some(properties) = properties {
            self.store_field(object, 1, properties);
        }
        let ty = Type::Closure(Box::new(to.clone()));
        Ok(self.body.emit(Op::MakeClosure { function: name, env: Some(object) }, ty))
    }

    /// Returns whether `value`, the result of the function that an adapter calls, is true.
    fn return_truth(&mut self, value: Value, span: Span) -> Lower<()> {
        let truth = if self.ty(value) == Type::Void { self.boolean(false) } else { self.truthy(value, span)? };
        self.return_value(truth, span)
    }

    /// Returns `value`, the result of type `from` of the function that an adapter calls.
    fn return_adapted(&mut self, value: Value, from: &Type, span: Span) -> Lower<()> {
        let ret = self.ret.clone();
        if *from == Type::Void && ret != Type::Void && !self.cx.fits(&Type::Undefined, &ret) {
            // A function that never returns goes where a value is asked for, and the ones that settle a promise are given
            // to a `then` whose callbacks may have to give one.
            self.is_no(crate::casts::kind_name(&self.cx.members(&ret)[0]));
            return Ok(());
        }
        let value = match from {
            _ if ret == Type::Void => value,
            // An overload as a value: its implementation gives the results of the others too.
            Type::Union(_) if self.cx.has_wider_list(from, &ret) => self.told(value, &ret, span)?,
            _ => self.taken(value, &ret, true),
        };
        self.return_value(value, span)
    }

    /// Whether a function with the signature `own` cannot be called through the one `given`, which passes it nothing it
    /// takes: the type of that parameter is `never`, of which there is no value.
    fn takes_never(&self, own: &Signature, given: &Signature) -> bool {
        let is_none = |ty: &Type| *ty == Type::Undefined;
        given
            .params
            .iter()
            .take(given.plain())
            .enumerate()
            .any(|(place, ty)| is_none(ty) && own.argument(place).is_some_and(|own| !self.cx.fits(ty, own)))
    }

    /// A closure of the function `name` of the module, whose code `lower` gives from its parameters the first time
    /// something asks for it, with the environment `env`.
    pub fn closure_of(
        &mut self,
        name: String,
        (signature, env): (Signature, Option<Value>),
        span: Span,
        lower: impl FnOnce(&mut FunctionCx<'_, '_>, &[Value]) -> Lower<()>,
    ) -> Lower<Value> {
        let own = name.starts_with(&format!("{}#", self.cx.out.name));
        let name = if own { name } else { format!("{}#{name}", self.cx.out.name) };
        if self.cx.made.insert(name.clone()) {
            let ty = env.map_or(Type::Ptr, |env| self.ty(env));
            let environment = Environment { ty, seen: None, places: Vec::new(), this: None, scope: None };
            crate::functions::emit(self.cx, name.clone(), span, &signature, Some(environment), lower)?;
        }
        Ok(self.body.emit(Op::MakeClosure { function: name, env }, Type::Closure(Box::new(signature))))
    }

    /// A function declared at the top level of a module as a value: a closure without an environment, whose code calls
    /// the function. A generic one has the type arguments of the place at `span` that takes it.
    pub fn function_value(&mut self, symbol: SymbolId, span: Span) -> Lower<Value> {
        let given = self.cx.given(span);
        let (function, ty) = self.function_named(symbol, (&given, None), span)?;
        let signature = self.cx.signature_of(ty, span)?;
        let own = self.cx.program().symbols[symbol].file == self.cx.file;
        let module = self.cx.out.name.clone();
        let name = if own { format!("{function}.@value") } else { format!("{module}#{function}.@value") };
        if self.cx.made.insert(name.clone()) {
            let thunk = self.thunk(&name, function, &signature);
            self.cx.out.functions.push(thunk);
        }
        let ty = Type::Closure(Box::new(signature));
        Ok(self.body.emit(Op::MakeClosure { function: name, env: None }, ty))
    }

    /// A function that takes an environment it does not read, and calls `function`.
    fn thunk(&self, name: &str, function: String, signature: &Signature) -> Function {
        let types = [&Type::Ptr].into_iter().chain(&signature.params);
        let params: Vec<Param> =
            (0..).map(Value).zip(types).map(|(value, ty)| Param { value, ty: ty.clone() }).collect();
        let args = params[1..].iter().map(|p| p.value).collect();
        let result = (signature.ret != Type::Void).then(|| Value(index(params.len())));
        let span = self.body.span;
        let inst = |result, op| Inst { result, op, unwind: None, span };
        let insts = vec![inst(result, Op::Call { function, args }), inst(None, Op::Return(result))];
        let blocks = vec![Block { params: Vec::new(), insts }];
        Function {
            name: name.to_owned(),
            params,
            ret: signature.ret.clone(),
            suspends: None,
            span,
            inlined: Vec::new(),
            locals: Vec::new(),
            blocks,
        }
    }
}
