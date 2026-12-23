//! `using` and `await using` (005 FR-003): the end of their block disposes of what they hold, the last one first, by
//! every way out, with the method it had when it was declared. What the disposal throws while another error leaves the block is a `SuppressedError` with both.

use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{Decl, Stmt, UsingDecl, VarDeclarator};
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
    /// Whether the declaration is an `await using`.
    is_async: bool,
    /// The waits of its block, when something in it waits.
    waits: Option<Waits>,
    /// The disposal methods that its fields held when it was declared, by name.
    read: Vec<(&'static str, Value)>,
    span: Span,
}

/// The waits of a block with an `await using`: it waits at least once when it ends, although all it holds is `null`, and
/// once for all the `null` it holds.
#[derive(Clone, Copy)]
pub(crate) struct Waits {
    /// Whether something still has to wait.
    owed: Var,
    /// Whether the block waited for a disposal, which pays for all that is owed.
    waited: Var,
    /// Whether the resource is the outermost one of the block, where what is owed is paid at the latest.
    is_last: bool,
}

impl FunctionCx<'_, '_> {
    /// The waits of the block of the statements `stmts`; none without an `await using`.
    pub fn waits_of<'s>(&mut self, mut stmts: impl Iterator<Item = &'s Stmt>) -> Option<Waits> {
        stmts.any(|stmt| matches!(stmt, Stmt::Decl(Decl::Using(using)) if using.is_await)).then(|| self.waits())
    }

    /// The waits of a block that starts here.
    pub fn waits(&mut self) -> Waits {
        let (owed, waited) = (self.body.var(Type::I1), self.body.var(Type::I1));
        self.set_flag(owed, false);
        self.set_flag(waited, false);
        Waits { owed, waited, is_last: true }
    }

    /// Declares the names of `using`, in a block with the waits `waits`, and runs `rest`, what follows it in its block.
    pub fn using(
        &mut self,
        using: &UsingDecl,
        waits: Option<Waits>,
        rest: &dyn Fn(&mut Self, Option<Waits>) -> Lower<()>,
    ) -> Lower<()> {
        self.resources((&using.decls, using.is_await), waits, rest)
    }

    fn resources(
        &mut self,
        (declarators, is_async): (&[VarDeclarator], bool),
        waits: Option<Waits>,
        rest: &dyn Fn(&mut Self, Option<Waits>) -> Lower<()>,
    ) -> Lower<()> {
        let Some((first, others)) = declarators.split_first() else { return rest(self, waits) };
        let Some(init) = &first.init else { return self.fail(first.span, "a `using` without a value") };
        let value = self.at(first.span, |f| f.expr(init))?;
        let types = vec![self.checked(init)?];
        let resource = self.resource((value, &types), (is_async, waits), first.span)?;
        self.bind(&first.name, value, &types, Mode::Declare)?;
        let inner = waits.map(|waits| Waits { is_last: false, ..waits });
        let after = self.body.block();
        self.with_cleanup(
            |f| {
                f.resources((others, is_async), inner, rest)?;
                f.body.jump(after);
                Ok(())
            },
            |f, error| f.dispose_after(&resource, error),
        )?;
        self.body.go_to(after);
        self.dispose(&resource)
    }

    /// What a `using` at `span` holds. TypeScript does not look at the values of a `for (using name of values)`.
    fn resource(
        &mut self,
        (value, types): (Value, &[TypeId]),
        (is_async, waits): (bool, Option<Waits>),
        span: Span,
    ) -> Lower<Resource> {
        let names = if is_async { &[ASYNC_DISPOSE, DISPOSE][..] } else { &[DISPOSE] };
        let empty = [well_known::NULL, well_known::UNDEFINED];
        let mut held = types.iter().flat_map(|ty| self.cx.type_members(*ty)).filter(|ty| !empty.contains(ty));
        if held.any(|ty| names.iter().all(|name| self.cx.results_of(&[ty], name).is_empty())) {
            return self.fail(span, "a `using` of a value without `[Symbol.dispose]`");
        }
        let mut read = Vec::new();
        for name in names {
            read.extend(self.method_now(value, (types, name, span))?.map(|method| (*name, method)));
        }
        Ok(Resource { value, types: types.to_vec(), is_async, waits, read, span })
    }

    /// The method that the field `name` of `value` holds now, `undefined` when its class has the method; none when no
    /// type of `types` has the property.
    fn method_now(&mut self, value: Value, of: (&[TypeId], &str, Span)) -> Lower<Option<Value>> {
        let (types, name, span) = of;
        let Some(ty) = self.property_type(types, name, span)? else { return Ok(None) };
        let ty = self.cx.union(&[ty, Type::Undefined]);
        self.method_in(value, of, &ty).map(Some)
    }

    fn method_in(&mut self, value: Value, of: (&[TypeId], &str, Span), ty: &Type) -> Lower<Value> {
        let (types, name, span) = of;
        match self.ty(value) {
            Type::Undefined | Type::Null => self.no_method(ty, span),
            Type::Union(_) => self.per_member(value, ty, |f, inner, _| f.method_in(inner, of, ty).map(Some)),
            _ => {
                let object = self.cast(value, &Type::Ptr);
                let holders = self.holders(object, types, Member::method(name));
                self.by_class(
                    object,
                    &holders,
                    (ty, span),
                    |f, _| f.no_method(ty, span),
                    |f| {
                        f.with_field(object, of, ty, |f, held| match held {
                            Some(held) => f.convert(held, ty, span).map(Some),
                            None => f.no_method(ty, span).map(Some),
                        })
                    },
                )
            }
        }
    }

    fn no_method(&mut self, ty: &Type, span: Span) -> Lower<Value> {
        let undefined = self.undefined();
        self.convert(undefined, ty, span)
    }

    /// The step of a `for (using name of values)`: `body` gets where to go on and where to stop once the value is
    /// disposed of.
    pub fn using_each(
        &mut self,
        (using, value, types): (&UsingDecl, Value, &[TypeId]),
        (next, exit): (BlockId, BlockId),
        body: impl FnOnce(&mut Self, BlockId, BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let waits = using.is_await.then(|| self.waits());
        let resource = self.resource((value, types), (using.is_await, waits), using.span)?;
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
        match resource.waits.filter(|waits| waits.is_last) {
            Some(waits) => self.and_always(|f| f.dispose_of(resource.value, resource), |f| f.pay(waits)),
            None => self.dispose_of(resource.value, resource),
        }
    }

    /// Runs `run`, and `after` whether it throws or not.
    fn and_always(&mut self, run: impl FnOnce(&mut Self) -> Lower<()>, after: impl Fn(&mut Self)) -> Lower<()> {
        let (failed, error) = self.join(Type::Ptr);
        let done = self.body.block();
        let outer = self.body.handler.replace(failed);
        run(self)?;
        self.body.jump(done);
        self.body.handler = outer;
        self.body.go_to(failed);
        after(self);
        self.body.end(Op::Throw(error));
        self.body.go_to(done);
        after(self);
        Ok(())
    }

    /// Waits when the block owes a wait and has not waited yet.
    fn pay(&mut self, waits: Waits) {
        let (owing, unpaid, paid) = (self.body.block(), self.body.block(), self.body.block());
        let owed = self.body.get(waits.owed);
        self.body.branch(owed, owing, paid);
        self.body.go_to(owing);
        let waited = self.body.get(waits.waited);
        self.body.branch(waited, paid, unpaid);
        self.body.go_to(unpaid);
        self.set_flag(waits.owed, false);
        self.next_microtask();
        self.body.jump(paid);
        self.body.go_to(paid);
    }

    fn dispose_of(&mut self, value: Value, resource: &Resource) -> Lower<()> {
        match self.ty(value) {
            Type::Undefined | Type::Null => {
                if let Some(waits) = resource.waits.filter(|_| resource.is_async) {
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
        if !resource.is_async {
            if let Some(waits) = resource.waits {
                self.pay(waits);
            }
            return self.call_disposer(object, (resource, DISPOSE)).map(drop);
        }
        let done = self.body.block();
        let missing = self.body.block();
        let is_async = self.call_disposer(object, (resource, ASYNC_DISPOSE))?;
        self.body.branch(is_async, done, missing);
        self.body.go_to(missing);
        // What the method throws is the reason of a promise that the block waits for.
        self.and_always(
            |f| f.call_disposer(object, (resource, DISPOSE)).map(drop),
            |f| {
                f.has_waited(resource);
                f.next_microtask();
            },
        )?;
        self.body.jump(done);
        self.body.go_to(done);
        Ok(())
    }

    fn has_waited(&mut self, resource: &Resource) {
        if let Some(waits) = resource.waits {
            self.set_flag(waits.waited, true);
        }
    }

    /// Calls the method `name` of `object` and waits for what it gives when it is a promise; whether the object has it.
    fn call_disposer(&mut self, object: Value, (resource, name): (&Resource, &'static str)) -> Lower<Value> {
        let (types, span) = (resource.types.as_slice(), resource.span);
        let member = Member::method(name);
        let holders = self.holders(object, types, member);
        let mut results = Vec::new();
        for ty in self.cx.results_of(types, name) {
            results.push(self.cx.value_type(ty, span)?);
        }
        let result = if name == ASYNC_DISPOSE { self.cx.union(&results) } else { Type::Undefined };
        let read = resource.read.iter().find(|(of, _)| *of == name).map(|(_, method)| *method);
        self.by_class(
            object,
            &holders,
            (&Type::I1, span),
            |f, key| {
                let value = f.invoke(object, (key, member), &[], (&result, span))?;
                f.settle(value, (resource, name))
            },
            |f| match read {
                Some(method) => f.call_read(method, (resource, name)),
                None => Ok(f.boolean(false)),
            },
        )
    }

    /// Calls `method`, which a field held; whether there was one.
    fn call_read(&mut self, method: Value, of: (&Resource, &'static str)) -> Lower<Value> {
        match self.ty(method) {
            Type::Union(_) => self.per_member(method, &Type::I1, |f, inner, _| f.call_read(inner, of).map(Some)),
            Type::Closure(signature) => {
                let args = self.passed(&[], &signature.params, of.0.span)?;
                let value = self.call_op(Op::CallIndirect { closure: method, args }, signature.ret.clone());
                self.settle(value, of)
            }
            _ => Ok(self.boolean(false)),
        }
    }

    /// Waits for `value`, what the method `name` gave, when it is the asynchronous one; `true`.
    fn settle(&mut self, value: Value, (resource, name): (&Resource, &'static str)) -> Lower<Value> {
        if name == ASYNC_DISPOSE {
            self.has_waited(resource);
            self.wait_until_settled(value, resource.span)?;
        }
        Ok(self.boolean(true))
    }
}
