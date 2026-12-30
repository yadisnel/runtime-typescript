//! The properties of a function that is a value (009 FR-008). The object that goes with the function is in the
//! environment of the closure that adapts it, so a change of its type keeps it and it is the same function.

use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::SeqExpr;
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::types::any_closure;

/// A property as a type names it: the types of its receiver, its name and where it is written.
type Named<'n> = (&'n [TypeId], &'n str, Span);

impl ModuleCx<'_> {
    /// The types with a signature to call among those of `ty`.
    pub fn functions_among(&self, ty: TypeId) -> Vec<TypeId> {
        self.type_members(ty).into_iter().filter(|member| self.is_callable(*member)).collect()
    }
}

impl FunctionCx<'_, '_> {
    /// The function of `seq`, its last part, with the object of its properties, the first one.
    pub fn function_object(&mut self, seq: &SeqExpr) -> Lower<Value> {
        let [properties, function] = seq.exprs.as_slice() else {
            return self.fail(seq.span, "a function with this object of its properties");
        };
        let (properties, function) = (self.expr(properties)?, self.expr(function)?);
        let Type::Closure(signature) = self.ty(function) else {
            return self.fail(seq.span, "the properties of this value");
        };
        self.adapted_with((function, Some(properties)), &signature, &signature, seq.span)
    }

    /// The object that goes with `function`; null when it has none.
    fn object_with(&mut self, function: Value, span: Span) -> Lower<Value> {
        let name = self.cx.over_functions(("@function_properties", 1, Type::Ptr), span, |f, params| {
            let (each, asked, held) = (f.body.block(), f.body.block(), f.body.block());
            let found = f.body.block();
            let current = f.body.block_param(each, any_closure());
            let properties = f.body.block_param(found, Type::Ptr);
            f.body.jump_with(each, params[0]);
            f.body.go_to(each);
            let environment = f.cast(current, &Type::Ptr);
            let null = f.body.emit(Op::Null, Type::Null);
            let null = f.cast(null, &Type::Ptr);
            let (is_none, none) = (f.compare(IntCond::Eq, environment, null), f.body.block());
            f.body.branch(is_none, none, asked);
            f.body.go_to(asked);
            let adapter = f.cx.adapter_env();
            let Type::Struct(shape) = adapter else { unreachable!("the environment of an adapter is an object") };
            let is_adapter = f.body.emit(Op::InstanceOf { value: environment, shape }, Type::I1);
            f.body.branch(is_adapter, held, none);
            f.body.go_to(none);
            f.body.jump_with(found, null);
            f.body.go_to(held);
            let environment = f.cast(environment, &adapter);
            let inner = f.load_field(environment, 0, any_closure());
            let own = f.load_field(environment, 1, Type::Ptr);
            let (has_none, is_own) = (f.compare(IntCond::Eq, own, null), f.body.block());
            let next = f.body.block();
            f.body.branch(has_none, next, is_own);
            f.body.go_to(next);
            f.body.jump_with(each, inner);
            f.body.go_to(is_own);
            f.body.jump_with(found, own);
            f.body.go_to(found);
            f.return_value(properties, span)
        })?;
        let args = vec![self.cast(function, &any_closure())];
        Ok(self.call_op(Op::Call { function: name, args }, Type::Ptr))
    }

    /// What `own` gives with the object that goes with `function`, and `without` when there is none, as a `result`.
    pub fn with_properties(
        &mut self,
        function: Value,
        (result, span): (&Type, Span),
        own: impl FnOnce(&mut Self, Value) -> Lower<Value>,
        without: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let object = self.object_with(function, span)?;
        let null = self.body.emit(Op::Null, Type::Null);
        let null = self.cast(null, &Type::Ptr);
        let has_none = self.compare(IntCond::Eq, object, null);
        let (join, out) = self.join(result.clone());
        let (missing, held) = (self.body.block(), self.body.block());
        self.body.branch(has_none, missing, held);
        self.body.go_to(missing);
        let value = without(self)?;
        self.body.jump_with(join, value);
        self.body.go_to(held);
        let value = own(self, object)?;
        let value = self.convert(value, result, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// The property `name` of `function`: `undefined` for an optional one that it was not given.
    pub fn read_of_function(&mut self, function: Value, (receivers, name, span): Named<'_>) -> Lower<Value> {
        let Some(ty) = self.property_type(receivers, name, span)? else {
            return self.fail(span, format!("the member `{name}` of a function"));
        };
        self.with_properties(
            function,
            (&ty, span),
            |f, object| f.read_property(object, receivers, name, span),
            |f| {
                if let Some(undefined) = f.absent(&ty, span)? {
                    return Ok(undefined);
                }
                f.wrong_property(name);
                Ok(f.never(ty.clone()))
            },
        )
    }

    /// Writes the property `name` of `function`, which throws when it was not given one.
    pub fn write_of_function(
        &mut self,
        function: Value,
        (receivers, name, span): Named<'_>,
        value: Value,
    ) -> Lower<()> {
        self.with_properties(
            function,
            (&Type::Undefined, span),
            |f, object| {
                f.write_property(object, receivers, name, value, span)?;
                Ok(f.undefined())
            },
            |f| {
                f.wrong_property(name);
                Ok(f.undefined())
            },
        )?;
        Ok(())
    }
}
