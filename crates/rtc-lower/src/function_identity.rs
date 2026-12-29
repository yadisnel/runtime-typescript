//! Which function a closure is, for `===` and the keys of `Map` and `Set` (003, 019 FR-005). A closure is the address
//! of its code and its environment. One that adapts another to a wider type has code and an environment of its own, and
//! it is the same function, so what counts is the closure it holds.

use rtc_ir::inst::{BinaryOp, ConvertOp, IntCond};
use rtc_ir::{Field, Op, Signature, Type, Value};
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::types::any_closure;

impl ModuleCx<'_> {
    /// The environment of the functions that adapt a closure: one shape in the whole program, with the closure whatever
    /// its type is, and the object of its properties when it goes with one (`function_objects.rs`).
    pub fn adapter_env(&mut self) -> Type {
        self.shape(
            "@adapter.@env",
            vec![
                Field { name: "function".to_owned(), ty: any_closure(), optional: false },
                Field { name: "properties".to_owned(), ty: Type::Ptr, optional: false },
            ],
        )
    }

    /// The function `name` of the module, over values of any function type, whose code `lower` gives the first time.
    pub fn over_functions(
        &mut self,
        (name, params, ret): (&str, usize, Type),
        span: Span,
        lower: impl FnOnce(&mut FunctionCx<'_, '_>, &[Value]) -> Lower<()>,
    ) -> Lower<String> {
        let name = format!("{}#{name}", self.out.name);
        if self.made.insert(name.clone()) {
            let signature = Signature::new(vec![any_closure(); params], ret);
            emit(self, name.clone(), span, &signature, None, lower)?;
        }
        Ok(name)
    }
}

impl FunctionCx<'_, '_> {
    /// Whether two closures are the same function.
    pub fn same_function(&mut self, left: Value, right: Value, span: Span) -> Lower<Value> {
        let name = self.cx.over_functions(("@same_function", 2, Type::I1), span, |f, params| {
            let [left, right] = [params[0], params[1]].map(|closure| f.identity(closure));
            let code = f.compare(IntCond::Eq, left.0, right.0);
            let environment = f.compare(IntCond::Eq, left.1, right.1);
            let same = f.binary(BinaryOp::Band, code, environment, Type::I1);
            f.return_value(same, span)
        })?;
        let args = [left, right].map(|closure| self.cast(closure, &any_closure())).to_vec();
        Ok(self.call_op(Op::Call { function: name, args }, Type::I1))
    }

    /// The hash of a closure, the same for two that are the same function.
    pub fn function_hash(&mut self, closure: Value, span: Span) -> Lower<Value> {
        let name = self.cx.over_functions(("@function_hash", 1, Type::I32), span, |f, params| {
            let (code, environment) = f.identity(params[0]);
            let op = Op::Convert { op: ConvertOp::Sitof, ty: Type::F64, arg: code };
            let code = f.body.emit(op, Type::F64);
            let secret = f.int(Type::I32, 0);
            let code = f.call_runtime("rt_number_hash", vec![code, secret]);
            let environment = f.call_runtime("rt_object_hash", vec![environment]);
            let hash = f.binary(BinaryOp::Bxor, code, environment, Type::I32);
            f.return_value(hash, span)
        })?;
        let args = vec![self.cast(closure, &any_closure())];
        Ok(self.call_op(Op::Call { function: name, args }, Type::I32))
    }

    /// The environment of a closure, the same for two that are the same function; null when it has none.
    pub fn function_environment(&mut self, closure: Value, span: Span) -> Lower<Value> {
        let name = self.cx.over_functions(("@function_environment", 1, Type::Ptr), span, |f, params| {
            let (_, environment) = f.identity(params[0]);
            f.return_value(environment, span)
        })?;
        let args = vec![self.cast(closure, &any_closure())];
        Ok(self.call_op(Op::Call { function: name, args }, Type::Ptr))
    }

    /// The address of the code of the function that `closure` is, and its environment.
    fn identity(&mut self, closure: Value) -> (Value, Value) {
        let adapter = self.cx.adapter_env();
        let (each, held, asked) = (self.body.block(), self.body.block(), self.body.block());
        let found = self.body.block();
        let current = self.body.block_param(each, any_closure());
        self.body.jump_with(each, closure);
        self.body.go_to(each);
        let environment = self.cast(current, &Type::Ptr);
        let null = self.body.emit(Op::Null, Type::Null);
        let null = self.cast(null, &Type::Ptr);
        let is_none = self.compare(IntCond::Eq, environment, null);
        self.body.branch(is_none, found, asked);
        self.body.go_to(asked);
        let Type::Struct(shape) = adapter else { unreachable!("the environment of an adapter is an object") };
        let is_adapter = self.body.emit(Op::InstanceOf { value: environment, shape }, Type::I1);
        self.body.branch(is_adapter, held, found);
        self.body.go_to(held);
        let environment_of_adapter = self.cast(environment, &adapter);
        let inner = self.load_field(environment_of_adapter, 0, any_closure());
        self.body.jump_with(each, inner);
        self.body.go_to(found);
        (self.cast(current, &Type::I64), environment)
    }
}
