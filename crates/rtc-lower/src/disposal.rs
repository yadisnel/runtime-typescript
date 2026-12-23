//! `using` and `await using` (005 FR-003): the end of their block disposes of what they hold, the last one first, by
//! every way out. What the disposal throws while another error leaves the block is a `SuppressedError` with both.

use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{UsingDecl, VarDeclarator};
use rtc_swc::common::Span;
use rtc_types::intern::{TypeId, well_known};

use crate::body::Var;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::destructure::Mode;

const DISPOSE: &str = "[Symbol.dispose]";
const ASYNC_DISPOSE: &str = "[Symbol.asyncDispose]";

/// What the end of a block disposes of.
struct Resource {
    value: Value,
    /// The checker's types of the value.
    types: Vec<TypeId>,
    waits: Option<Waits>,
    span: Span,
}

/// The waits of a block with an `await using`: it waits at least once when it ends, although all it holds is `null`.
#[derive(Clone, Copy)]
struct Waits {
    /// Whether something still has to wait.
    owed: Var,
    /// Whether the resource is the outermost one of the declaration, where what is owed is paid.
    is_last: bool,
}

impl FunctionCx<'_, '_> {
    /// Declares the names of `using` and runs `rest`, what follows it in its block.
    pub fn using(&mut self, using: &UsingDecl, rest: &dyn Fn(&mut Self) -> Lower<()>) -> Lower<()> {
        let owed = using.is_await.then(|| self.body.var(Type::I1));
        if let Some(owed) = owed {
            self.set_flag(owed, false);
        }
        self.resources(&using.decls, owed.map(|owed| Waits { owed, is_last: true }), rest)
    }

    fn resources(
        &mut self,
        declarators: &[VarDeclarator],
        waits: Option<Waits>,
        rest: &dyn Fn(&mut Self) -> Lower<()>,
    ) -> Lower<()> {
        let Some((first, others)) = declarators.split_first() else { return rest(self) };
        let Some(init) = &first.init else { return self.fail(first.span, "a `using` without a value") };
        let value = self.at(first.span, |f| f.expr(init))?;
        let types = vec![self.checked(init)?];
        self.bind(&first.name, value, &types, Mode::Declare)?;
        let resource = self.resource((value, types), waits, first.span)?;
        let inner = waits.map(|waits| Waits { is_last: false, ..waits });
        let after = self.body.block();
        self.with_cleanup(
            |f| {
                f.resources(others, inner, rest)?;
                f.body.jump(after);
                Ok(())
            },
            |f, error| f.dispose_after(&resource, error),
        )?;
        self.body.go_to(after);
        self.dispose(&resource)
    }

    /// What a `using` at `span` holds. TypeScript does not look at the values of a `for (using name of values)`.
    fn resource(&self, (value, types): (Value, Vec<TypeId>), waits: Option<Waits>, span: Span) -> Lower<Resource> {
        let names = if waits.is_some() { &[DISPOSE, ASYNC_DISPOSE][..] } else { &[DISPOSE] };
        let empty = [well_known::NULL, well_known::UNDEFINED];
        let mut held = types.iter().flat_map(|ty| self.cx.type_members(*ty)).filter(|ty| !empty.contains(ty));
        if held.any(|ty| names.iter().all(|name| self.cx.results_of(&[ty], name).is_empty())) {
            return self.fail(span, "a `using` of a value without `[Symbol.dispose]`");
        }
        Ok(Resource { value, types, waits, span })
    }

    /// The step of a `for (using name of values)`: `body` gets where to go on and where to stop once the value is
    /// disposed of.
    pub fn using_each(
        &mut self,
        (using, value, types): (&UsingDecl, Value, &[TypeId]),
        (next, exit): (BlockId, BlockId),
        body: impl FnOnce(&mut Self, BlockId, BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let waits = using.is_await.then(|| Waits { owed: self.body.var(Type::I1), is_last: true });
        if let Some(waits) = waits {
            self.set_flag(waits.owed, false);
        }
        let resource = self.resource((value, types.to_vec()), waits, using.span)?;
        let ends = [(self.body.block(), next), (self.body.block(), exit)];
        self.with_cleanup(|f| body(f, ends[0].0, ends[1].0), |f, error| f.dispose_after(&resource, error))?;
        for (end, then) in ends {
            self.body.go_to(end);
            self.dispose(&resource)?;
            self.body.jump(then);
        }
        Ok(())
    }

    /// Disposes of `resource` on the way out by `error`, when there is one.
    fn dispose_after(&mut self, resource: &Resource, error: Option<Value>) -> Lower<()> {
        let Some(error) = error else { return self.dispose(resource) };
        let (failed, thrown) = self.join(Type::Ptr);
        let disposed = self.body.block();
        let outer = self.body.handler.replace(failed);
        self.dispose(resource)?;
        self.body.jump(disposed);
        self.body.handler = outer;
        self.body.go_to(failed);
        let both = self.call_runtime("rt_error_suppress", vec![thrown, error]);
        self.body.end(Op::Throw(both));
        self.body.go_to(disposed);
        Ok(())
    }

    fn dispose(&mut self, resource: &Resource) -> Lower<()> {
        self.dispose_of(resource.value, resource)?;
        let Some(waits) = resource.waits.filter(|waits| waits.is_last) else { return Ok(()) };
        let (owing, paid) = (self.body.block(), self.body.block());
        let owed = self.body.get(waits.owed);
        self.body.branch(owed, owing, paid);
        self.body.go_to(owing);
        self.next_microtask();
        self.body.jump(paid);
        self.body.go_to(paid);
        Ok(())
    }

    fn dispose_of(&mut self, value: Value, resource: &Resource) -> Lower<()> {
        match self.ty(value) {
            Type::Undefined | Type::Null => {
                if let Some(waits) = resource.waits {
                    self.set_flag(waits.owed, true);
                }
                Ok(())
            }
            Type::Union(_) => {
                let undefined = Type::Undefined;
                self.per_member(value, &undefined, |f, inner, _| {
                    f.dispose_of(inner, resource)?;
                    Ok(Some(f.undefined()))
                })?;
                Ok(())
            }
            _ => self.dispose_object(value, resource),
        }
    }

    fn dispose_object(&mut self, value: Value, resource: &Resource) -> Lower<()> {
        let object = self.cast(value, &Type::Ptr);
        let Some(waits) = resource.waits else {
            return self.call_disposer(object, (resource, DISPOSE)).map(drop);
        };
        let done = self.body.block();
        let missing = self.body.block();
        let is_async = self.call_disposer(object, (resource, ASYNC_DISPOSE))?;
        self.body.branch(is_async, done, missing);
        self.body.go_to(missing);
        self.call_disposer(object, (resource, DISPOSE))?;
        self.next_microtask();
        self.body.jump(done);
        self.body.go_to(done);
        self.set_flag(waits.owed, false);
        Ok(())
    }

    /// Calls the method `name` of `object` and waits for what it gives when it is a promise; whether the object has it.
    fn call_disposer(&mut self, object: Value, (resource, name): (&Resource, &str)) -> Lower<Value> {
        let (types, span) = (resource.types.as_slice(), resource.span);
        let member = Member::method(name);
        let holders = self.holders(object, types, member);
        let waits = name == ASYNC_DISPOSE;
        let mut results = Vec::new();
        for ty in self.cx.results_of(types, name) {
            results.push(self.cx.value_type(ty, span)?);
        }
        if results.is_empty() && holders.classes.is_empty() {
            return Ok(self.boolean(false));
        }
        let result = if waits { self.cx.union(&results) } else { Type::Undefined };
        self.by_class(
            object,
            &holders,
            (&Type::I1, span),
            |f, key| {
                let value = f.invoke(object, (key, member), &[], (&result, span))?;
                f.settle(value, waits, span)
            },
            |f| {
                f.with_field(object, (types, name, span), &Type::I1, |f, held| {
                    let Some(held) = held else { return Ok(Some(f.boolean(false))) };
                    let Type::Closure(signature) = f.ty(held) else { return Ok(Some(f.boolean(false))) };
                    let args = f.passed(&[], &signature.params, span)?;
                    let value = f.call_op(Op::CallIndirect { closure: held, args }, signature.ret.clone());
                    f.settle(value, waits, span).map(Some)
                })
            },
        )
    }

    /// Waits for `value` when `waits` says so; `true`.
    fn settle(&mut self, value: Value, waits: bool, span: Span) -> Lower<Value> {
        if waits {
            self.wait_until_settled(value, span)?;
        }
        Ok(self.boolean(true))
    }
}
