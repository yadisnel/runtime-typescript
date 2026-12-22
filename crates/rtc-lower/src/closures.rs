//! Closures (009 FR-008): a struct with what they capture and a pointer to their code, or the pointer alone when they
//! capture nothing.

use rtc_ir::{Block, Field, Function, Inst, Op, Param, Signature, Type, Value};
use rtc_swc::ast::{Expr, FnExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::context::{FunctionCx, Lower};
use crate::functions::{Environment, Source};
use crate::places::Place;
use crate::ssa::index;

/// The captured variables, each with its place in the environment.
type Places = Vec<(SymbolId, Place)>;

impl FunctionCx<'_, '_> {
    /// The closure of a function written inside this one, called `name`, whose checker's type is `ty`.
    pub fn closure(&mut self, name: &str, source: &Source<'_>, ty: TypeId) -> Lower<Value> {
        self.cx.runs_through(source)?;
        let signature = self.cx.signature_of(ty, source.span)?;
        let captured = self.cx.captures.of(source.span).to_vec();
        let name = self.cx.unique_name(name.to_owned());
        let (env, places) = self.environment(&name, &captured, source.span)?;
        let environment = Environment { ty: env.map_or(Type::Ptr, |env| self.ty(env)), places };
        crate::functions::lower(self.cx, name.clone(), source, &signature, Some(environment))?;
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
        let value = self.closure(&format!("{}.{name}", self.name), &source, ty)?;
        if let Some(symbol) = symbol {
            self.define(symbol, value, expr.span())?;
        }
        Ok(value)
    }

    /// The struct with the captured variables, and where the closure finds each one.
    fn environment(&mut self, name: &str, captured: &[SymbolId], span: Span) -> Lower<(Option<Value>, Places)> {
        if captured.is_empty() {
            return Ok((None, Vec::new()));
        }
        let (mut fields, mut places, mut values) = (Vec::new(), Vec::new(), Vec::new());
        for (position, &symbol) in captured.iter().enumerate() {
            let value = self.capture(symbol, span)?;
            let field = index(position);
            let place = match self.cx.captures.cells.get(&symbol) {
                Some(cell) => Place::CapturedCell { field, late: cell.late },
                None => Place::Captured(field),
            };
            places.push((symbol, place));
            let field_name = self.cx.program().symbols[symbol].name.clone();
            fields.push(Field { name: field_name, ty: self.ty(value), optional: false });
            values.push(value);
        }
        let shape = self.cx.shape(&format!("{name}.@env"), fields);
        let env = self.alloc(shape);
        for (position, value) in values.into_iter().enumerate() {
            self.store_field(env, index(position), value);
        }
        Ok((Some(env), places))
    }

    /// A function declared at the top level of a module as a value: a closure without an environment, whose code calls
    /// the function.
    pub fn function_value(&mut self, symbol: SymbolId, span: Span) -> Lower<Value> {
        let (function, signature) = self.function_named(symbol, span)?;
        let own = self.cx.program().symbols[symbol].file == self.cx.file;
        let module = self.cx.out.name.clone();
        let name = if own { format!("{function}.@value") } else { format!("{module}#{function}.@value") };
        if !self.cx.out.functions.iter().any(|f| f.name == name) {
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
        let inst = |result, op| Inst { result, op, unwind: None, js: None, span };
        let insts = vec![inst(result, Op::Call { function, args }), inst(None, Op::Return(result))];
        let blocks = vec![Block { params: Vec::new(), insts }];
        Function { name: name.to_owned(), params, ret: signature.ret.clone(), is_async: false, span, blocks }
    }
}
