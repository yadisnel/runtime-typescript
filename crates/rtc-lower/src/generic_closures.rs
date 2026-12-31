//! Generic functions that a binding holds: one declared inside another function, and an arrow or
//! a function expression that a name is declared with. Their code depends on the type arguments of each use, so the
//! binding keeps what they capture, or `null` when they capture nothing, and each use makes the closure it needs.

use rtc_analysis::called::{function_arguments, held_arguments};
use rtc_analysis::model::FunctionId;
use rtc_analysis::mono::{extended, outer};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Signature, Type as Checked};
use rtc_types::ir::SymbolId;

use crate::captures::declared;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;
use crate::functions::{Environment, Source, lower};
use crate::overloads::implements;
use crate::ssa::index;

impl ModuleCx<'_> {
    /// The generic function that `symbol` always holds, unless a module declares it at its top level.
    pub fn generic_function(&self, symbol: SymbolId) -> Option<FunctionId> {
        let symbol = declared(self.program(), symbol);
        let id = self.shared.model.function_of(symbol).filter(|_| !self.is_function(symbol))?;
        let Checked::Object { calls, .. } = self.structure(self.program().symbols[symbol].ty) else { return None };
        // A type written for the binding may make it a function that is not generic.
        // With overloads, its code may have type parameters that they do not.
        let is_generic = implements(self.shared.model, id) && !self.shared.model.functions[id].type_params.is_empty();
        (is_generic || calls.iter().any(|call| !call.type_params.is_empty())).then_some(id)
    }
}

impl FunctionCx<'_, '_> {
    /// Gives `symbol` the generic function that `init` writes.
    pub fn define_generic(&mut self, symbol: SymbolId, init: &Expr) -> Lower<()> {
        let source = match bare(init) {
            Expr::Arrow(arrow) => Some(Source::arrow(arrow)),
            Expr::Fn(function) => Source::function(&function.function),
            _ => None,
        };
        let Some(source) = source else { return self.fail(init.span(), "this generic function") };
        let own = if let Expr::Fn(function) = bare(init) { function.ident.as_ref() } else { None };
        // The checker gives the name of the expression a symbol only where its code can read it.
        let own = own.filter(|ident| self.cx.declared(ident).is_ok()).map(|ident| self.open(ident)).transpose()?;
        let kept = self.generic_closures(symbol, &source)?;
        for symbol in own.into_iter().chain([symbol]) {
            self.define(symbol, kept, init.span())?;
        }
        Ok(())
    }

    /// Lowers the generic function `source`, which `symbol` holds, with each list of type arguments the program gives
    /// it here. The value is what they capture.
    pub fn generic_closures(&mut self, symbol: SymbolId, source: &Source<'_>) -> Lower<Value> {
        let Some(id) = self.cx.generic_function(symbol) else {
            return self.fail(source.span, "a generic function as a value");
        };
        let captured = self.cx.captures.of(source.span).to_vec();
        let this = if self.cx.captures.uses_this(source.span) { self.this_object() } else { None };
        let name = format!("{}.{}", self.name, self.cx.symbol_name(symbol));
        let (kept, places) = self.environment(&name, &captured, this, source.span)?;
        let shape = kept.map(|kept| self.ty(kept));
        let shared = self.cx.shared;
        let around = outer(shared.model, shared.model.functions[id].parent, &self.cx.env);
        let instances = shared.instances.functions.get(&id).into_iter().flatten();
        for (env, name) in instances.filter(|(env, _)| env.starts_with(&around)) {
            // The code of a `finally` is lowered once for each way out of its `try`.
            if !self.cx.made.insert(name.clone()) {
                continue;
            }
            let ty = self.cx.instantiated(self.cx.program().symbols[symbol].ty, env, Some(id));
            let this = this.map(|_| index(captured.len()));
            let (places, seen) = (places.clone(), shape.clone());
            let environment = Environment { ty: Type::Ptr, seen, places, this, scope: self.scope };
            let outside = std::mem::replace(&mut self.cx.env, env.clone());
            let done = lower(self.cx, name.clone(), source, ty, Some(environment));
            self.cx.env = outside;
            done?;
        }
        let kept = kept.unwrap_or_else(|| self.body.emit(Op::Null, Type::Null));
        Ok(self.cast(kept, &Type::Ptr))
    }

    /// The closure of the generic function `id`, which `symbol` holds, with the type arguments given at `span`.
    /// A call goes through the signature `called`.
    pub fn generic_value(
        &mut self,
        symbol: SymbolId,
        id: FunctionId,
        called: Option<&Signature>,
        span: Span,
    ) -> Lower<Value> {
        let shared = self.cx.shared;
        let info = &shared.model.functions[id];
        let given = self.cx.given(span);
        let around = outer(shared.model, info.parent, &self.cx.env);
        let none_told = given.is_empty() && called.is_none();
        let held = || held_arguments(shared.model, &mut shared.types.borrow_mut(), symbol, &around);
        let given = none_told.then(held).flatten().unwrap_or_else(|| {
            function_arguments(shared.model, &mut shared.types.borrow_mut(), (id, &around), (&given, called))
        });
        let env = extended(around, &info.type_params, &given);
        let Some(name) = shared.instances.name_of(id, &env) else {
            return self.fail(span, "a function the analysis did not find");
        };
        let kept = self.read(symbol, span)?;
        let held = &self.cx.program().symbols[declared(self.cx.program(), symbol)];
        let ty = self.cx.instantiated(held.ty, &env, Some(id));
        let signature = self.cx.signature_of(ty, span)?;
        if held.file != self.cx.file {
            let mut whole = signature.clone();
            whole.params.insert(0, Type::Ptr);
            self.cx.declare(name, whole);
        }
        let ty = Type::Closure(Box::new(signature));
        Ok(self.body.emit(Op::MakeClosure { function: name.to_owned(), env: Some(kept) }, ty))
    }
}
