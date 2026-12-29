//! The calls of native code (060 `contracts/ffi-calls.md`): the shims of the crates, through the C ABI, and the jobs that
//! settle a promise.

use rtc_ir::inst::{ConvertOp, IntCond};
use rtc_ir::{Op, RuntimeFunction, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::{Span, Spanned};

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower};

/// How a value of `ty` goes through the C ABI.
fn passed(ty: &Type) -> Type {
    match ty {
        Type::I1 => Type::I8,
        ty if ty.is_object() && *ty != Type::Str => Type::Ptr,
        ty => ty.clone(),
    }
}

impl FunctionCx<'_, '_> {
    /// The call of the shim `name` of a crate, with the types of its declaration, which `callee` reads.
    pub fn call_of_shim(&mut self, name: &str, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Value> {
        let ty = self.checked(callee)?;
        let signature = self.cx.signature_of(ty, callee.span())?;
        let mut args = Vec::new();
        for value in self.args(arguments, false, &signature.params)? {
            args.push(match self.ty(value) {
                Type::I1 => self.convert_with(ConvertOp::Uext, value, Type::I8),
                ty if passed(&ty) == ty => value,
                ty => self.cast(value, &passed(&ty)),
            });
        }
        let mut params: Vec<Type> = signature.params.iter().map(passed).collect();
        let ret = passed(&signature.ret);
        if matches!(ret, Type::Ptr | Type::Str) {
            params.push(Type::I8);
            let region = self.made_region(arguments.span)?;
            args.push(self.int(Type::I8, region));
        }
        if self.cx.out.runtime_function(name).is_none() {
            let signature = Signature::new(params, ret.clone());
            let shim = RuntimeFunction { name: name.to_owned(), signature, safepoint: true, nothrow: false };
            self.cx.out.runtime.push(shim);
        }
        let given = self.call_op(Op::CallRuntime { function: name.to_owned(), args }, ret);
        Ok(match signature.ret {
            Type::I1 => {
                let zero = self.int(Type::I8, 0);
                self.compare(IntCond::Ne, given, zero)
            }
            ret if ret.is_object() && ret != Type::Str => self.cast(given, &ret),
            _ => given,
        })
    }

    fn convert_with(&mut self, op: ConvertOp, arg: Value, ty: Type) -> Value {
        self.body.emit(Op::Convert { op, ty: ty.clone(), arg }, ty)
    }

    /// What `name` asks of the job `id`, one of a slow function of a crate: to wait for it, or what it left.
    pub fn about_job(&mut self, name: &str, id: &Expr, span: Span) -> Lower<Value> {
        if name == "ffiWait" { self.slow_work("rt_ffi_wait", &[id], span) } else { self.job_finish(id, span) }
    }

    /// The bytes that the job `id` left.
    fn job_finish(&mut self, id: &Expr, span: Span) -> Lower<Value> {
        let id = self.expr(id)?;
        let region = self.made_region(span)?;
        let region = self.int(Type::I8, region);
        Ok(self.call_runtime("rt_ffi_finish", vec![id, region]))
    }
}
