//! The types of the instructions: what each one takes and what it gives.

use crate::func::{Function, Module, Param, Shape, Suspends};
use crate::inst::{BinaryOp, ConvertOp, Edge, Inst, IntCond, IntOp, Op, Region, UnaryOp, Value};
use crate::types::{Signature, Type};

type Typed<T> = Result<T, String>;

/// The types of the values of a function, known as the walk over its blocks reaches their definitions.
#[derive(Debug)]
pub struct Typing<'a> {
    module: &'a Module,
    function: &'a Function,
    types: Vec<Option<Type>>,
}

/// An error unless `condition` holds.
fn ensure(condition: bool, message: impl FnOnce() -> String) -> Typed<()> {
    if condition { Ok(()) } else { Err(message()) }
}

fn same(found: &Type, expected: &Type, what: &str) -> Typed<()> {
    ensure(found.is_held_as(expected), || format!("{what} is {found}, expected {expected}"))
}

impl<'a> Typing<'a> {
    /// The typing of `function` of `module`, with the types of every parameter.
    #[must_use]
    pub fn new(module: &'a Module, function: &'a Function) -> Self {
        let mut out = Self { module, function, types: Vec::new() };
        let of_blocks = function.blocks.iter().flat_map(|b| &b.params);
        for Param { value, ty } in function.params.iter().chain(of_blocks) {
            out.define(*value, ty.clone());
        }
        out
    }

    /// Records the type of `value`.
    pub fn define(&mut self, value: Value, ty: Type) {
        let index = value.0 as usize;
        if self.types.len() <= index {
            self.types.resize(index + 1, None);
        }
        self.types[index] = Some(ty);
    }

    /// The type of each of the first values of the function, at least `count`; `void` for one without a definition.
    #[must_use]
    pub fn into_types(self, count: usize) -> Vec<Type> {
        let missing = count.saturating_sub(self.types.len());
        let types = self.types.into_iter().map(|ty| ty.unwrap_or(Type::Void));
        types.chain(std::iter::repeat_n(Type::Void, missing)).collect()
    }

    /// The type of `value`.
    ///
    /// # Errors
    ///
    /// When no definition has been reached.
    pub fn of(&self, value: Value) -> Result<&Type, String> {
        self.types.get(value.0 as usize).and_then(Option::as_ref).ok_or_else(|| format!("{value} has no type"))
    }

    /// Checks the operands and the edges of `inst` and gives the type of its value, `void` when it has none.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    pub fn check(&self, inst: &Inst) -> Result<Type, String> {
        let ty = self.op(&inst.op)?;
        if let Some(edge) = &inst.unwind {
            // A tuple shown as one of wider elements has no room for every value of them.
            let is_store = matches!(inst.op, Op::StoreField { .. });
            ensure(is_store || self.module.can_throw(inst), || {
                "it cannot throw, but it has an unwind edge".to_owned()
            })?;
            self.edge(edge, &[&Type::Ptr])?;
        }
        ensure(inst.result.is_none() || ty != Type::Void, || "it gives no value, but it defines one".to_owned())?;
        Ok(ty)
    }

    /// Checks the operands of `op` and gives the type of its value, `void` when it has none. A pass that is changing a
    /// function asks for it before the edges of its instructions are right again.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    pub fn op(&self, op: &Op) -> Result<Type, String> {
        match op {
            Op::Iconst { ty, value } => constant(ty, *value),
            Op::Fconst { ty, .. } => {
                ensure(ty.is_float(), || format!("{ty} is not a float type"))?;
                Ok(ty.clone())
            }
            Op::Strconst(_) => Ok(Type::Str),
            Op::Bigconst(_) => Ok(Type::BigInt),
            Op::Bytesconst(_) => Ok(Type::Ptr),
            Op::LoadConstant(id) => {
                let first = self.module.constants.get(*id as usize).and_then(|constant| constant.objects.first());
                first.map(|object| object.ty.clone()).ok_or_else(|| format!("there is no constant {id}"))
            }
            Op::Null => Ok(Type::Null),
            Op::Undefined => Ok(Type::Undefined),
            Op::Int { args, .. } => {
                let ty = self.pair(*args)?;
                ensure(ty.int_bits().is_some_and(|b| b > 1), || format!("{ty} has no integer arithmetic"))?;
                Ok(ty.clone())
            }
            Op::IntOrNull { union, op, args, .. } => self.int_or_null(*union, *op, *args),
            Op::Binary { op, args } => self.binary(*op, *args),
            Op::Unary { op, arg } => self.unary(*op, *arg),
            Op::Convert { op, ty, arg } => convert(*op, self.of(*arg)?, ty),
            Op::Icmp { cond, args } => {
                let ty = self.pair(*args)?;
                let identity = ty.is_object() && matches!(cond, IntCond::Eq | IntCond::Ne);
                ensure(ty.int_bits().is_some() || identity, || format!("{ty} has no comparison `{}`", cond.name()))?;
                Ok(Type::I1)
            }
            Op::Fcmp { args, .. } => {
                let ty = self.pair(*args)?;
                ensure(ty.is_float(), || format!("{ty} is not a float type"))?;
                Ok(Type::I1)
            }
            Op::PreemptCheck | Op::Safepoint | Op::Breakpoint => Ok(Type::Void),
            op => self.memory(op),
        }
    }

    /// The type of both operands, which must be the same.
    fn pair(&self, args: [Value; 2]) -> Typed<&Type> {
        let (left, right) = (self.of(args[0])?, self.of(args[1])?);
        ensure(left == right, || format!("the operands are {left} and {right}"))?;
        Ok(left)
    }

    fn int_or_null(&self, union: u32, op: IntOp, args: [Value; 2]) -> Typed<Type> {
        ensure(!matches!(op, IntOp::Div | IntOp::Rem), || format!("`{}` always fits or throws", op.name()))?;
        let ty = self.pair(args)?;
        ensure(ty.int_bits().is_some_and(|b| b > 1), || format!("{ty} has no integer arithmetic"))?;
        let members = self.module.unions.get(union as usize).ok_or_else(|| format!("there is no union {union}"))?;
        let fits = members.len() == 2 && members.contains(ty) && members.contains(&Type::Null);
        ensure(fits, || format!("the union {union} is not one of {ty} and null"))?;
        Ok(Type::Union(union))
    }

    fn binary(&self, op: BinaryOp, args: [Value; 2]) -> Typed<Type> {
        let ty = self.pair(args)?;
        let (fits, result) = match op {
            BinaryOp::Strcmp => (*ty == Type::Str, Type::I32),
            BinaryOp::Streq => (*ty == Type::Str, Type::I1),
            BinaryOp::Band | BinaryOp::Bor | BinaryOp::Bxor => (ty.int_bits().is_some(), ty.clone()),
            BinaryOp::Ishl | BinaryOp::Sshr | BinaryOp::Ushr | BinaryOp::Rotl => {
                (ty.int_bits().is_some_and(|b| b > 1), ty.clone())
            }
            _ => (ty.is_float(), ty.clone()),
        };
        ensure(fits, || format!("`{}` does not take {ty}", op.name()))?;
        Ok(result)
    }

    fn unary(&self, op: UnaryOp, arg: Value) -> Typed<Type> {
        let ty = self.of(arg)?;
        let result = match (op, ty) {
            (
                UnaryOp::Fneg | UnaryOp::Fabs | UnaryOp::Fsqrt | UnaryOp::Ffloor | UnaryOp::Fceil | UnaryOp::Fwhole,
                Type::F32 | Type::F64,
            ) => ty.clone(),
            (UnaryOp::Bnot, _) if ty.int_bits().is_some() => ty.clone(),
            (UnaryOp::Popcnt | UnaryOp::Clz | UnaryOp::Ctz | UnaryOp::Bswap, _)
                if ty.int_bits().is_some_and(|b| b > 1) =>
            {
                ty.clone()
            }
            (UnaryOp::ArrayLen, Type::Array(_)) => Type::I64,
            (UnaryOp::UnionTag, Type::Union(_)) | (UnaryOp::PromiseState, Type::Promise(_)) => Type::I32,
            (UnaryOp::PromiseValue, Type::Promise(value)) if **value != Type::Void => (**value).clone(),
            (UnaryOp::PromiseReason, Type::Promise(_)) => Type::Ptr,
            _ => return Err(format!("`{}` does not take {ty}", op.name())),
        };
        Ok(result)
    }

    fn memory(&self, op: &Op) -> Typed<Type> {
        match op {
            Op::Alloc { region, ty, capacity } => self.alloc(*region, ty, *capacity),
            Op::FrameSpace(types) => frame_space(types),
            Op::LoadField { object, field } => Ok(self.field(*object, *field)?.0.clone()),
            Op::HasField { object, field } => {
                let (_, optional) = self.field(*object, *field)?;
                ensure(optional, || format!("the field {field} is always present"))?;
                Ok(Type::I1)
            }
            Op::StoreField { object, field, value, .. } => {
                same(self.of(*value)?, self.field(*object, *field)?.0, "the value")?;
                Ok(Type::Void)
            }
            Op::LoadElem { array, index } => {
                same(self.of(*index)?, &Type::I64, "the index")?;
                Ok(self.element(*array)?.clone())
            }
            Op::StoreElem { array, index, value, .. } => {
                same(self.of(*index)?, &Type::I64, "the index")?;
                same(self.of(*value)?, self.element(*array)?, "the value")?;
                Ok(Type::Void)
            }
            Op::LoadBytes { ty, array, at, .. } => {
                self.number_in_bytes(ty, [*array, *at])?;
                Ok(ty.clone())
            }
            Op::StoreBytes { array, at, value, .. } => {
                self.number_in_bytes(self.of(*value)?, [*array, *at])?;
                Ok(Type::Void)
            }
            Op::ArrayPush { array, value, .. } => {
                same(self.of(*value)?, self.element(*array)?, "the value")?;
                Ok(Type::Void)
            }
            Op::ArrayOf { object, .. } => {
                same(self.of(*object)?, &Type::Ptr, "the object")?;
                Ok(Type::I1)
            }
            Op::ArrayTruncate { array, length } => {
                same(self.of(*length)?, &Type::I64, "the length")?;
                self.element(*array)?;
                Ok(Type::Void)
            }
            Op::LoadGlobal(global) => Ok(self.global(*global)?.clone()),
            Op::StoreGlobal { global, value } => {
                same(self.of(*value)?, self.global(*global)?, "the value")?;
                Ok(Type::Void)
            }
            op => self.tagged(op),
        }
    }

    fn alloc(&self, region: Region, ty: &Type, capacity: Option<Value>) -> Typed<Type> {
        match (ty, capacity) {
            (Type::Struct(_) | Type::Array(_), Some(held)) if region == Region::Beside => {
                self.of(held)?;
            }
            (Type::Struct(_) | Type::Array(_), None) if region == Region::Beside => {
                return Err("`alloc_beside` needs the value the object will hold".to_owned());
            }
            (Type::Struct(_), Some(place)) if region == Region::Place => {
                same(self.of(place)?, &Type::RawPtr, "the place")?;
            }
            (Type::Struct(_), None) if region != Region::Place => {}
            (Type::Array(_), Some(capacity)) if !matches!(region, Region::Stack | Region::Place) => {
                same(self.of(capacity)?, &Type::I64, "the capacity")?;
            }
            (Type::Struct(_), Some(_)) => return Err("only an array has a capacity".to_owned()),
            (Type::Array(_), None) => return Err("an array needs a capacity".to_owned()),
            _ => return Err(format!("`{}` does not allocate {ty}", region.name())),
        }
        Ok(ty.clone())
    }

    fn shape(&self, object: Value) -> Typed<&'a Shape> {
        match self.of(object)? {
            Type::Struct(id) => Ok(&self.module.shapes[*id as usize]),
            other => Err(format!("{object} is {other}, not an object with a shape")),
        }
    }

    /// The type of a field, and whether it is optional.
    fn field(&self, object: Value, field: u32) -> Typed<(&'a Type, bool)> {
        let shape = self.shape(object)?;
        let found = shape.fields.get(field as usize).map(|f| (&f.ty, f.optional));
        found.ok_or_else(|| format!("the shape {} has no field {field}", shape.name))
    }

    fn element(&self, array: Value) -> Typed<&Type> {
        match self.of(array)? {
            Type::Array(element) => Ok(element),
            other => Err(format!("{array} is {other}, not an array")),
        }
    }

    /// Checks an access to the bytes of a number of type `ty` in an array of bytes.
    fn number_in_bytes(&self, ty: &Type, [array, at]: [Value; 2]) -> Typed<()> {
        same(self.element(array)?, &Type::I8, "the element")?;
        same(self.of(at)?, &Type::I64, "the place")?;
        ensure(ty.is_float() || ty.int_bits().is_some_and(|bits| bits > 1), || {
            format!("{ty} has no bytes to read or write")
        })
    }

    fn global(&self, global: u32) -> Typed<&'a Type> {
        self.module.globals.get(global as usize).map(|g| &g.ty).ok_or_else(|| format!("there is no global {global}"))
    }

    fn member(&self, union: u32, member: u32) -> Typed<&'a Type> {
        let members = self.module.unions.get(union as usize).ok_or_else(|| format!("there is no union {union}"))?;
        members.get(member as usize).ok_or_else(|| format!("the union {union} has no member {member}"))
    }

    fn tagged(&self, op: &Op) -> Typed<Type> {
        match op {
            Op::MakeUnion { union, member, value } => {
                same(self.of(*value)?, self.member(*union, *member)?, "the value")?;
                Ok(Type::Union(*union))
            }
            Op::UnionPayload { value, member } => match self.of(*value)? {
                Type::Union(union) => Ok(self.member(*union, *member)?.clone()),
                other => Err(format!("{value} is {other}, not a union")),
            },
            Op::InstanceOf { value, shape } => self.of_class(*value, *shape).map(|_| Type::I1),
            Op::ShapeIndex { value, shapes } => {
                ensure(!shapes.is_empty(), || "the list has no shape".to_owned())?;
                shapes.iter().try_for_each(|shape| self.of_class(*value, *shape).map(|_| ()))?;
                Ok(Type::I32)
            }
            Op::CheckedCast { value, shape } => self.of_class(*value, *shape),
            Op::MakeClosure { function, env } => self.closure(function, *env),
            Op::BindClosure { closure, object } => {
                same(self.of(*object)?, &Type::Ptr, "the object")?;
                match self.of(*closure)? {
                    ty @ Type::Closure(_) => Ok(ty.clone()),
                    ty => Err(format!("{closure} is {ty}, not a closure")),
                }
            }
            Op::Call { function, args } => {
                let signature = self.signature_of(function)?;
                self.args(args, &signature.params)?;
                Ok(signature.ret)
            }
            Op::CallRuntime { function, args } => {
                let runtime = self.module.runtime_function(function);
                let runtime = runtime.ok_or_else(|| format!("the runtime function {function} is not declared"))?;
                self.args(args, &runtime.signature.params)?;
                Ok(runtime.signature.ret.clone())
            }
            Op::CallIndirect { closure, args } => match self.of(*closure)? {
                Type::Closure(signature) => {
                    self.args(args, &signature.params)?;
                    Ok(signature.ret.clone())
                }
                other => Err(format!("{closure} is {other}, not a closure")),
            },
            Op::CallVirtual { object, slot, args } => self.virtual_call(*object, *slot, args),
            op => self.promise(op),
        }
    }

    fn signature_of(&self, function: &str) -> Typed<Signature> {
        self.module.signature_of(function).ok_or_else(|| format!("the function @{function} is not declared"))
    }

    /// The object `value` as one of the class of `shape`.
    fn of_class(&self, value: Value, shape: u32) -> Typed<Type> {
        let ty = self.of(value)?;
        ensure(matches!(ty, Type::Ptr | Type::Struct(_)), || format!("{value} is {ty}, not an object"))?;
        ensure(self.module.shapes.len() > shape as usize, || format!("there is no shape {shape}"))?;
        Ok(Type::Struct(shape))
    }

    fn closure(&self, function: &str, env: Option<Value>) -> Typed<Type> {
        let Signature { params, ret, .. } = self.signature_of(function)?;
        let Some((first, rest)) = params.split_first() else {
            return Err(format!("@{function} has no parameter for its environment"));
        };
        let found = env.map_or(Ok(&Type::Ptr), |env| self.of(env))?;
        same(found, first, "the environment")?;
        Ok(Type::closure(rest.to_vec(), ret))
    }

    fn virtual_call(&self, object: Value, slot: u32, args: &[Value]) -> Typed<Type> {
        let shape = self.shape(object)?;
        let vtable = shape.vtable.ok_or_else(|| format!("the shape {} has no vtable", shape.name))?;
        let slot = self.module.vtables[vtable as usize].slots.get(slot as usize);
        let slot = slot.ok_or_else(|| "the vtable has no such slot".to_owned())?;
        self.args(args, &slot.signature.params[1..])?;
        Ok(slot.signature.ret.clone())
    }

    /// Checks the arguments of a call or an edge against the types they fill.
    fn args(&self, args: &[Value], params: &[Type]) -> Typed<()> {
        ensure(args.len() == params.len(), || format!("{} arguments, expected {}", args.len(), params.len()))?;
        for (arg, param) in args.iter().zip(params) {
            same(self.of(*arg)?, param, &format!("the argument {arg}"))?;
        }
        Ok(())
    }

    /// Checks the arguments of an edge against the parameters of its block; `first` has the types of the
    /// parameters that the edge itself fills.
    fn edge(&self, edge: &Edge, first: &[&Type]) -> Typed<()> {
        let block = &self.function.blocks[edge.block.0 as usize];
        let params: Vec<Type> = block.params.iter().map(|p| p.ty.clone()).collect();
        for (position, received) in first.iter().enumerate() {
            let Some(param) = params.get(position) else {
                return Err(format!("{} has no parameter for the {received} it receives", edge.block));
            };
            let what =
                if position == 0 { "the first parameter".to_owned() } else { format!("parameter {}", position + 1) };
            same(param, received, &format!("{what} of {}", edge.block))?;
        }
        self.args(&edge.args, &params[first.len()..]).map_err(|e| format!("the edge to {}: {e}", edge.block))
    }

    fn promise(&self, op: &Op) -> Typed<Type> {
        match op {
            Op::PromiseNew { ty, .. } => return Ok(Type::promise(ty.clone())),
            Op::PromiseOwn => {
                self.in_async()?;
                return Ok(self.function.ret.clone());
            }
            Op::PromiseOf { promise, .. } => return self.promised(*promise).map(|_| Type::I1),
            Op::PromiseResolve { promise, value } => {
                let expected = self.promised(*promise)?;
                self.optional(*value, expected)?;
            }
            Op::PromiseReject { promise, error } => {
                self.promised(*promise)?;
                self.error(*error)?;
            }
            Op::PromiseWait { promise, state, resume } => {
                self.promised(*promise)?;
                let expected = Signature::new(vec![self.of(*state)?.clone()], Type::Void);
                let found = self.module.signature_of(resume).ok_or_else(|| format!("@{resume} does not exist"))?;
                ensure(found == expected, || format!("@{resume} does not take the state alone"))?;
            }
            op => self.terminator(op)?,
        }
        Ok(Type::Void)
    }

    /// The type of the value of a promise.
    fn promised(&self, promise: Value) -> Typed<&Type> {
        match self.of(promise)? {
            Type::Promise(value) => Ok(value),
            other => Err(format!("{promise} is {other}, not a promise")),
        }
    }

    /// Checks a value that is absent when its type is `void`.
    fn optional(&self, value: Option<Value>, expected: &Type) -> Typed<()> {
        let found = value.map_or(Ok(&Type::Void), |v| self.of(v))?;
        same(found, expected, "the value")
    }

    fn error(&self, error: Value) -> Typed<()> {
        let ty = self.of(error)?;
        ensure(matches!(ty, Type::Ptr | Type::Struct(_)), || format!("the error is {ty}, not an object"))
    }

    fn in_async(&self) -> Typed<()> {
        let is_async = self.function.suspends.is_some_and(|suspends| suspends.promise.is_some());
        ensure(is_async, || "it is only for `async` functions".to_owned())
    }

    /// The signature of the function that goes on with this generator.
    fn resumed(&self) -> Typed<&Signature> {
        match (&self.function.ret, self.function.suspends) {
            (Type::Closure(signature), Some(Suspends { promise: None, .. })) => Ok(signature),
            _ => Err("it is only for generators".to_owned()),
        }
    }

    /// The edge of a point where a generator stops, whose block gets the arguments of the next call.
    fn goes_on(&self, then: &Edge, signature: &Signature) -> Typed<()> {
        self.edge(then, &signature.params.iter().collect::<Vec<_>>())
    }

    /// `value`, which a call that goes on with the generator gives, or which it calls `tell` with.
    fn yielded(&self, value: Value, tell: Option<Value>, signature: &Signature) -> Typed<()> {
        let Some(tell) = tell else { return self.optional(Some(value), &signature.ret) };
        let told = Signature::new(vec![self.of(value)?.clone()], Type::Void);
        same(self.of(tell)?, &Type::Closure(Box::new(told)), "the function that gets the value")?;
        same(&signature.ret, &Type::Void, "what the generator gives")
    }

    fn terminator(&self, op: &Op) -> Typed<()> {
        match op {
            Op::Jump(edge) => self.edge(edge, &[]),
            Op::Branch { cond, then, otherwise } => {
                same(self.of(*cond)?, &Type::I1, "the condition")?;
                self.edge(then, &[])?;
                self.edge(otherwise, &[])
            }
            Op::Switch { value, default, cases } => {
                let ty = self.of(*value)?;
                ensure(ty.int_bits().is_some(), || format!("{ty} is not an integer type"))?;
                self.edge(default, &[])?;
                cases.iter().try_for_each(|(case, edge)| constant(ty, *case).and_then(|_| self.edge(edge, &[])))
            }
            Op::Return(value) => match &self.function.ret {
                Type::Promise(inner) if self.function.suspends.is_some() => self.optional(*value, inner),
                Type::Closure(resumed) if self.function.suspends.is_some() => self.optional(*value, &resumed.ret),
                ret => self.optional(*value, ret),
            },
            Op::Throw(error) => self.error(*error),
            Op::Begin { then } => self.goes_on(then, self.resumed()?),
            Op::Yield { value, tell, then } => {
                let signature = self.resumed()?;
                self.yielded(*value, *tell, signature)?;
                self.goes_on(then, signature)
            }
            Op::Suspend { promise, then } => {
                ensure(self.function.suspends.is_some(), || "it is only for `async` functions".to_owned())?;
                let value = Some(self.promised(*promise)?).filter(|v| **v != Type::Void);
                self.edge(then, value.as_slice())
            }
            _ => Ok(()),
        }
    }
}

/// The type of an integer constant, whose value must fit in it as a signed number; a boolean is 0 or 1.
/// `ty`, the type of the integer `value`.
pub(crate) fn constant(ty: &Type, value: i64) -> Typed<Type> {
    let bits = ty.int_bits().ok_or_else(|| format!("{ty} is not an integer type"))?;
    let fits = if bits == 1 { matches!(value, 0 | 1) } else { value >> (bits - 1) == value >> 63 };
    ensure(fits, || format!("{value} does not fit in {ty}"))?;
    Ok(ty.clone())
}

fn convert(op: ConvertOp, from: &Type, to: &Type) -> Typed<Type> {
    let widths = (from.int_bits(), to.int_bits());
    let fits = match op {
        ConvertOp::Sext => matches!(widths, (Some(a), Some(b)) if 1 < a && a < b),
        ConvertOp::Uext => matches!(widths, (Some(a), Some(b)) if a < b),
        ConvertOp::Trunc => matches!(widths, (Some(a), Some(b)) if a > b && b > 1),
        ConvertOp::Sitof | ConvertOp::Uitof => widths.0.is_some_and(|b| b > 1) && to.is_float(),
        ConvertOp::Ftosi | ConvertOp::Ftoui => from.is_float() && widths.1.is_some_and(|b| b > 1),
        ConvertOp::Fext => (from, to) == (&Type::F32, &Type::F64),
        ConvertOp::Ftrunc => (from, to) == (&Type::F64, &Type::F32),
        ConvertOp::ToInt => (from, to) == (&Type::F64, &Type::I32),
        ConvertOp::Cast => {
            let closures = matches!((from, to), (Type::Closure(_), Type::Closure(_)));
            // `null`, `undefined`, a string and a symbol are held as pointers too.
            let held = matches!((from, to), (Type::Str | Type::Symbol | Type::Null | Type::Undefined, Type::Ptr));
            // What a list of strings keeps after its elements.
            let kept = matches!((from, to), (Type::Ptr, Type::Str));
            // The environment and the address of the code of a closure.
            let parts = matches!((from, to), (Type::Closure(_), Type::Ptr | Type::I64));
            // The bits of an integer, with a sign or without.
            let bits = matches!(widths, (Some(a), Some(b)) if a == b);
            closures || bits || parts || held || kept || (from.is_object() && to.is_object())
        }
    };
    ensure(fits, || format!("`{}` does not convert {from} to {to}", op.name()))?;
    Ok(to.clone())
}

/// The type of a place of the frame for an object of one of `types`.
fn frame_space(types: &[Type]) -> Typed<Type> {
    if types.is_empty() || types.iter().any(|ty| !matches!(ty, Type::Struct(_))) {
        return Err("a place of the frame is for objects with a shape".to_owned());
    }
    Ok(Type::RawPtr)
}
