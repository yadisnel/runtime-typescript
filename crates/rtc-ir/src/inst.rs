//! The instructions of the IR (009 FR-001, `contracts/ir-types.md`).

use crate::func::Span;
use crate::text::Wtf8;
use crate::types::Type;

/// A value of a function, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Value(pub u32);

/// A block of a function, by its position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

/// Declares an enum whose variants each have the name the text format gives them.
macro_rules! named {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $text:literal,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$variant_meta])* $variant,)* }

        impl $name {
            /// Every variant.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// Its name in the text format.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $text,)* }
            }

            /// The variant with this name.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.name() == name)
            }
        }
    };
}

named! {
    /// Integer arithmetic.
    IntOp {
        /// Addition.
        Add = "iadd",
        /// Subtraction.
        Sub = "isub",
        /// Multiplication.
        Mul = "imul",
        /// Division, truncated.
        Div = "idiv",
        /// Remainder, with the sign of the dividend.
        Rem = "irem",
    }
}

named! {
    /// What an integer operation does when its result does not fit.
    Overflow {
        /// It throws `ERR_INT_OVERFLOW`.
        Checked = "checked",
        /// It keeps the low bits.
        Wrapping = "wrapping",
    }
}

/// The suffix of [`Op::IntOrNull`] in the text format, where the others have an [`Overflow`].
pub(crate) const OR_NULL: &str = "or_null";

named! {
    /// An operation on two values of the same type whose result depends only on them.
    BinaryOp {
        /// Float addition.
        Fadd = "fadd",
        /// Float subtraction.
        Fsub = "fsub",
        /// Float multiplication.
        Fmul = "fmul",
        /// Float division.
        Fdiv = "fdiv",
        /// The `%` of ECMAScript.
        Frem = "frem",
        /// The `**` of ECMAScript.
        Fpow = "fpow",
        /// The smaller of two floats: NaN if one is, and −0 below 0.
        Fmin = "fmin",
        /// The larger of two floats: NaN if one is, and 0 above −0.
        Fmax = "fmax",
        /// Bitwise and.
        Band = "band",
        /// Bitwise or.
        Bor = "bor",
        /// Bitwise exclusive or.
        Bxor = "bxor",
        /// Shift left.
        Ishl = "ishl",
        /// Shift right that copies the sign.
        Sshr = "sshr",
        /// Shift right that brings zeros in.
        Ushr = "ushr",
        /// Rotation to the left.
        Rotl = "rotl",
        /// The order of two strings by UTF-16 code units: negative, zero or positive.
        Strcmp = "strcmp",
        /// Whether two strings are equal.
        Streq = "streq",
    }
}

named! {
    /// An operation on one value.
    UnaryOp {
        /// Float negation.
        Fneg = "fneg",
        /// Float without its sign.
        Fabs = "fabs",
        /// Square root.
        Fsqrt = "fsqrt",
        /// The nearest whole float that is not above.
        Ffloor = "ffloor",
        /// The nearest whole float that is not below.
        Fceil = "fceil",
        /// Float without its fraction.
        Fwhole = "fwhole",
        /// Bitwise not.
        Bnot = "bnot",
        /// How many bits are 1.
        Popcnt = "popcnt",
        /// How many bits are 0 above the highest 1: the width for 0.
        Clz = "clz",
        /// How many bits are 0 below the lowest 1: the width for 0.
        Ctz = "ctz",
        /// The bytes in the opposite order.
        Bswap = "bswap",
        /// The length of an array.
        ArrayLen = "array_len",
        /// The index of the member a union value holds.
        UnionTag = "union_tag",
        /// The state of a promise: 0 pending, 1 fulfilled, 2 rejected.
        PromiseState = "promise_state",
        /// The value of a fulfilled promise.
        PromiseValue = "promise_value",
        /// The error of a rejected promise.
        PromiseReason = "promise_reason",
    }
}

named! {
    /// A conversion to another type.
    ConvertOp {
        /// Signed integer to a wider one.
        Sext = "sext",
        /// Unsigned integer to a wider one.
        Uext = "uext",
        /// Integer to a narrower one, keeping the low bits.
        Trunc = "trunc",
        /// Signed integer to float.
        Sitof = "sitof",
        /// Unsigned integer to float.
        Uitof = "uitof",
        /// Float with an integer value in range to a signed integer.
        Ftosi = "ftosi",
        /// Float with an integer value in range to an unsigned integer.
        Ftoui = "ftoui",
        /// `f32` to `f64`.
        Fext = "fext",
        /// `f64` to `f32`, to the nearest.
        Ftrunc = "ftrunc",
        /// The `ToInt32` of ECMAScript.
        ToInt = "toint",
        /// A pointer type to another, unchecked.
        Cast = "cast",
    }
}

named! {
    /// A comparison of integers, or of the identity of two objects.
    IntCond {
        /// Equal.
        Eq = "eq",
        /// Different.
        Ne = "ne",
        /// Less, signed.
        Slt = "slt",
        /// Less or equal, signed.
        Sle = "sle",
        /// Greater, signed.
        Sgt = "sgt",
        /// Greater or equal, signed.
        Sge = "sge",
        /// Less, unsigned.
        Ult = "ult",
        /// Less or equal, unsigned.
        Ule = "ule",
        /// Greater, unsigned.
        Ugt = "ugt",
        /// Greater or equal, unsigned.
        Uge = "uge",
    }
}

named! {
    /// A comparison of floats, false with a NaN except `ne`.
    FloatCond {
        /// Equal.
        Eq = "eq",
        /// Different.
        Ne = "ne",
        /// Less.
        Lt = "lt",
        /// Less or equal.
        Le = "le",
        /// Greater.
        Gt = "gt",
        /// Greater or equal.
        Ge = "ge",
    }
}

named! {
    /// Where an allocation goes (008).
    Region {
        /// The frame of the function.
        Stack = "alloc_stack",
        /// The arena of the request.
        Arena = "alloc_arena",
        /// The heap of the core.
        Heap = "alloc_heap",
        /// The arena when a value it will hold is in one, and else the heap.
        Beside = "alloc_beside",
    }
}

named! {
    /// How the island emitter computes an instruction with 64-bit integers (FR-017).
    JsNumber {
        /// As a `number`: its values are shown to stay within ±(2^53 − 1).
        Number = "number",
        /// As a `bigint`.
        BigInt = "bigint",
    }
}

impl Region {
    /// The region of a promise in the text format, after a point; none for the regions that take no promise.
    #[must_use]
    pub fn suffix(self) -> &'static str {
        if self == Region::Arena { "arena" } else { "heap" }
    }

    /// The region whose suffix is `text`.
    #[must_use]
    pub fn from_suffix(text: &str) -> Option<Self> {
        [Region::Arena, Region::Heap].into_iter().find(|region| region.suffix() == text)
    }
}

/// An edge to a block, with the values of its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The block.
    pub block: BlockId,
    /// The arguments. The unwind edge and the edge of `suspend` give those after the first parameter.
    pub args: Vec<Value>,
}

/// What an instruction does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// An integer constant.
    Iconst {
        /// The type of the result.
        ty: Type,
        /// The value.
        value: i64,
    },
    /// A float constant, by its bits; an `f32` uses the low 32.
    Fconst {
        /// The type of the result.
        ty: Type,
        /// The bits.
        bits: u64,
    },
    /// A string constant.
    Strconst(Wtf8),
    /// A `bigint` constant: its decimal digits, with a `-` when it is negative.
    Bigconst(String),
    /// The address of constant bytes in read-only memory, in an object that only the runtime reads.
    Bytesconst(Vec<u8>),
    /// `null`.
    Null,
    /// `undefined`.
    Undefined,
    /// Integer arithmetic.
    Int {
        /// The operation.
        op: IntOp,
        /// What it does when the result does not fit.
        overflow: Overflow,
        /// Whether the operands are unsigned.
        unsigned: bool,
        /// The arguments.
        args: [Value; 2],
    },
    /// A sum, a difference or a product of integers as a `T | null`, which is null when the result does not fit.
    IntOrNull {
        /// The union of the type of the operands and `null`.
        union: u32,
        /// The operation.
        op: IntOp,
        /// Whether the operands are unsigned.
        unsigned: bool,
        /// The arguments.
        args: [Value; 2],
    },
    /// An operation on two values.
    Binary {
        /// The operation.
        op: BinaryOp,
        /// The arguments.
        args: [Value; 2],
    },
    /// An operation on one value.
    Unary {
        /// The operation.
        op: UnaryOp,
        /// The operand.
        arg: Value,
    },
    /// A conversion.
    Convert {
        /// The operation.
        op: ConvertOp,
        /// The type of the result.
        ty: Type,
        /// The operand.
        arg: Value,
    },
    /// A comparison of integers or of object identity.
    Icmp {
        /// The condition.
        cond: IntCond,
        /// The arguments.
        args: [Value; 2],
    },
    /// A comparison of floats.
    Fcmp {
        /// The condition.
        cond: FloatCond,
        /// The arguments.
        args: [Value; 2],
    },
    /// An allocation, with its capacity for an array and, for `alloc_beside`, the value it will hold.
    Alloc {
        /// Where it goes.
        region: Region,
        /// The type of the result.
        ty: Type,
        /// The capacity of an array, or the value the object of an `alloc_beside` will hold.
        capacity: Option<Value>,
    },
    /// The value of a field.
    LoadField {
        /// The object.
        object: Value,
        /// The index of the field.
        field: u32,
    },
    /// Stores a field and marks it present.
    StoreField {
        /// The object.
        object: Value,
        /// The index of the field.
        field: u32,
        /// The value.
        value: Value,
        /// Whether it runs the write barrier with the arena check.
        barrier: bool,
    },
    /// Whether an optional field is present.
    HasField {
        /// The object.
        object: Value,
        /// The index of the field.
        field: u32,
    },
    /// The element of an array, unchecked.
    LoadElem {
        /// The array.
        array: Value,
        /// The index.
        index: Value,
    },
    /// Stores an element of an array, unchecked.
    StoreElem {
        /// The array.
        array: Value,
        /// The index.
        index: Value,
        /// The value.
        value: Value,
        /// Whether it runs the write barrier with the arena check.
        barrier: bool,
    },
    /// Drops the elements of an array from a length on, which is not above the one it has.
    ArrayTruncate {
        /// The array.
        array: Value,
        /// The new length.
        length: Value,
    },
    /// Appends an element to an array.
    ArrayPush {
        /// The array.
        array: Value,
        /// The value.
        value: Value,
        /// Whether it runs the write barrier with the arena check.
        barrier: bool,
    },
    /// The value of a module binding.
    LoadGlobal(u32),
    /// Stores a module binding.
    StoreGlobal {
        /// The index of the global.
        global: u32,
        /// The value.
        value: Value,
    },
    /// A union value that holds `value` as its member `member`.
    MakeUnion {
        /// The index of the union.
        union: u32,
        /// The index of the member.
        member: u32,
        /// The value.
        value: Value,
    },
    /// The value of the member `member`, which the union must hold.
    UnionPayload {
        /// The value.
        value: Value,
        /// The index of the member.
        member: u32,
    },
    /// Whether an object is of the class of a shape or of a subclass.
    InstanceOf {
        /// The value.
        value: Value,
        /// The index of the shape.
        shape: u32,
    },
    /// An object as one of the class of a shape: throws `ERR_BAD_CAST` when it is of another class.
    CheckedCast {
        /// The value.
        value: Value,
        /// The index of the shape.
        shape: u32,
    },
    /// A closure.
    MakeClosure {
        /// The name of the function.
        function: String,
        /// The environment, when it captures.
        env: Option<Value>,
    },
    /// A closure with an object as its environment when it has none, and else the closure itself.
    BindClosure {
        /// The closure.
        closure: Value,
        /// The object, a `ptr`.
        object: Value,
    },
    /// A call of a function.
    Call {
        /// The name of the function.
        function: String,
        /// The arguments.
        args: Vec<Value>,
    },
    /// A call of a closure.
    CallIndirect {
        /// The closure.
        closure: Value,
        /// The arguments.
        args: Vec<Value>,
    },
    /// A call through the vtable of the receiver.
    CallVirtual {
        /// The object.
        object: Value,
        /// The index of the slot.
        slot: u32,
        /// The arguments.
        args: Vec<Value>,
    },
    /// A call of a runtime function.
    CallRuntime {
        /// The name of the function.
        function: String,
        /// The arguments.
        args: Vec<Value>,
    },
    /// Goes to a block.
    Jump(Edge),
    /// Goes to one of two blocks.
    Branch {
        /// The condition.
        cond: Value,
        /// The edge taken when the condition holds, or when the promise resolves.
        then: Edge,
        /// The edge taken otherwise.
        otherwise: Edge,
    },
    /// Goes to the block of the case equal to the value.
    Switch {
        /// The value.
        value: Value,
        /// The edge of the values without a case.
        default: Edge,
        /// The values with an edge of their own.
        cases: Vec<(i64, Edge)>,
    },
    /// Ends the function.
    Return(Option<Value>),
    /// Throws an error.
    Throw(Value),
    /// A place the program never reaches.
    Unreachable,
    /// Waits for a promise and continues at a block, whose first parameter is its value.
    Suspend {
        /// The promise.
        promise: Value,
        /// The edge taken when the condition holds, or when the promise resolves.
        then: Edge,
    },
    /// The start of the body of a generator: gives its caller the function that goes on from here.
    Begin {
        /// The edge taken when that function is called. Its block gets the arguments of the call first.
        then: Edge,
    },
    /// Ends a call of the function that goes on with a generator. The next one continues at a block.
    Yield {
        /// What the call gives, or what it calls `tell` with.
        value: Value,
        /// The function that gets the value, in an `async` generator.
        tell: Option<Value>,
        /// The edge of the next call. Its block gets the arguments of the call first.
        then: Edge,
    },
    /// Calls a function with the state of an `async` function in a microtask once a promise is settled.
    PromiseWait {
        /// The promise.
        promise: Value,
        /// The state.
        state: Value,
        /// The function, which takes the state.
        resume: String,
    },
    /// A pending promise.
    PromiseNew {
        /// Where it goes: the heap or the arena.
        region: Region,
        /// The type of its value.
        ty: Type,
    },
    /// The promise of the `async` function, which its return settles. [`Op::Suspend`] and this one are only in a
    /// function that waits.
    PromiseOwn,
    /// Whether a promise was made as a `promise <value>`: a place may show it as one of a wider value. Without `value`,
    /// whether an object that a place shows as a promise is one.
    PromiseOf {
        /// The promise.
        promise: Value,
        /// The text of the type of its value, the one of [`Module::identity`](crate::Module::identity).
        value: Option<String>,
    },
    /// Whether an object is an array of `element`: a place may show it as an array of a wider element, or as an object.
    ArrayOf {
        /// The object, a `ptr`.
        object: Value,
        /// The text of the type of its elements, the one of [`Module::identity`](crate::Module::identity).
        element: String,
    },
    /// Resolves a promise, without a value for `void`.
    PromiseResolve {
        /// The promise.
        promise: Value,
        /// The value.
        value: Option<Value>,
    },
    /// Rejects a promise.
    PromiseReject {
        /// The promise.
        promise: Value,
        /// The error.
        error: Value,
    },
    /// Yields to the reactor when it asks for it.
    PreemptCheck,
    /// A place where the collector may run.
    Safepoint,
    /// The `debugger` statement of a development build.
    Breakpoint,
}

/// An instruction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inst {
    /// The value it defines.
    pub result: Option<Value>,
    /// What it does.
    pub op: Op,
    /// The block that receives the error it throws, without it the error leaves the function.
    pub unwind: Option<Edge>,
    /// How the island emitter computes it.
    pub js: Option<JsNumber>,
    /// Its place in the source.
    pub span: Span,
}

impl Op {
    /// Whether it ends its block.
    #[must_use]
    pub fn is_terminator(&self) -> bool {
        matches!(
            self,
            Op::Jump(_)
                | Op::Branch { .. }
                | Op::Switch { .. }
                | Op::Return(_)
                | Op::Throw(_)
                | Op::Unreachable
                | Op::Begin { .. }
                | Op::Yield { .. }
                | Op::Suspend { .. }
        )
    }

    /// Whether it can throw; a call of a runtime function depends on the function
    /// ([`crate::Module::can_throw`]).
    #[must_use]
    pub fn may_throw(&self) -> bool {
        match self {
            Op::Int { op, overflow, .. } => {
                matches!(op, IntOp::Div | IntOp::Rem) || matches!(overflow, Overflow::Checked)
            }
            Op::Call { .. }
            | Op::CallIndirect { .. }
            | Op::CallVirtual { .. }
            | Op::CallRuntime { .. }
            | Op::CheckedCast { .. }
            | Op::Throw(_)
            | Op::PromiseWait { .. }
            // An array shown as one of a wider element has no room for every value of it, and a copy that the program
            // takes for the original is not written.
            | Op::StoreElem { .. }
            | Op::ArrayPush { .. }
            | Op::ArrayTruncate { .. }
            | Op::Suspend { .. } => true,
            _ => false,
        }
    }

    /// The edges it leaves by, without the unwind edge.
    #[must_use]
    pub fn edges(&self) -> Vec<&Edge> {
        match self {
            Op::Jump(edge)
            | Op::Begin { then: edge }
            | Op::Yield { then: edge, .. }
            | Op::Suspend { then: edge, .. } => {
                vec![edge]
            }
            Op::Branch { then, otherwise, .. } => vec![then, otherwise],
            Op::Switch { default, cases, .. } => [default].into_iter().chain(cases.iter().map(|(_, e)| e)).collect(),
            _ => Vec::new(),
        }
    }

    /// The values it reads, without the arguments of its edges.
    #[must_use]
    pub fn operands(&self) -> Vec<Value> {
        match self {
            Op::Int { args, .. }
            | Op::IntOrNull { args, .. }
            | Op::Binary { args, .. }
            | Op::Icmp { args, .. }
            | Op::Fcmp { args, .. } => args.to_vec(),
            Op::Unary { arg, .. } | Op::Convert { arg, .. } => vec![*arg],
            Op::Alloc { capacity: value, .. } | Op::MakeClosure { env: value, .. } | Op::Return(value) => {
                value.iter().copied().collect()
            }
            Op::StoreField { object, value, .. } | Op::BindClosure { closure: object, object: value } => {
                vec![*object, *value]
            }
            Op::LoadElem { array, index } => vec![*array, *index],
            Op::StoreElem { array, index, value, .. } => vec![*array, *index, *value],
            Op::ArrayPush { array, value, .. } => vec![*array, *value],
            Op::ArrayTruncate { array, length } => vec![*array, *length],
            Op::Call { args, .. } | Op::CallRuntime { args, .. } => args.clone(),
            Op::CallIndirect { closure: callee, args } | Op::CallVirtual { object: callee, args, .. } => {
                [*callee].into_iter().chain(args.iter().copied()).collect()
            }
            Op::PromiseResolve { promise: first, value: rest } | Op::Yield { value: first, tell: rest, .. } => {
                [*first].into_iter().chain(*rest).collect()
            }
            Op::PromiseReject { promise, error: other } | Op::PromiseWait { promise, state: other, .. } => {
                vec![*promise, *other]
            }
            Op::LoadField { object: value, .. }
            | Op::HasField { object: value, .. }
            | Op::StoreGlobal { value, .. }
            | Op::MakeUnion { value, .. }
            | Op::UnionPayload { value, .. }
            | Op::InstanceOf { value, .. }
            | Op::CheckedCast { value, .. }
            | Op::Branch { cond: value, .. }
            | Op::Switch { value, .. }
            | Op::Throw(value)
            | Op::PromiseOf { promise: value, .. }
            | Op::ArrayOf { object: value, .. }
            | Op::Suspend { promise: value, .. } => vec![*value],
            _ => Vec::new(),
        }
    }
}

impl Op {
    /// Replaces every value of [`Op::operands`] by what `map` gives for it.
    fn map_operands(&mut self, map: &impl Fn(Value) -> Value) {
        let each = |values: &mut [&mut Value]| values.iter_mut().for_each(|v| **v = map(**v));
        match self {
            Op::Int { args, .. }
            | Op::IntOrNull { args, .. }
            | Op::Binary { args, .. }
            | Op::Icmp { args, .. }
            | Op::Fcmp { args, .. } => each(&mut args.each_mut()),
            Op::Alloc { capacity: value, .. } | Op::MakeClosure { env: value, .. } | Op::Return(value) => {
                each(&mut value.iter_mut().collect::<Vec<_>>());
            }
            Op::StoreField { object: a, value: b, .. }
            | Op::BindClosure { closure: a, object: b }
            | Op::LoadElem { array: a, index: b }
            | Op::ArrayPush { array: a, value: b, .. }
            | Op::ArrayTruncate { array: a, length: b }
            | Op::PromiseReject { promise: a, error: b }
            | Op::PromiseWait { promise: a, state: b, .. } => each(&mut [a, b]),
            Op::StoreElem { array, index, value, .. } => each(&mut [array, index, value]),
            Op::Call { args, .. } | Op::CallRuntime { args, .. } => each(&mut args.iter_mut().collect::<Vec<_>>()),
            Op::CallIndirect { closure: callee, args } | Op::CallVirtual { object: callee, args, .. } => {
                each(&mut [callee]);
                each(&mut args.iter_mut().collect::<Vec<_>>());
            }
            Op::PromiseResolve { promise: first, value: rest } | Op::Yield { value: first, tell: rest, .. } => {
                each(&mut [first]);
                each(&mut rest.iter_mut().collect::<Vec<_>>());
            }
            Op::Unary { arg: value, .. }
            | Op::Convert { arg: value, .. }
            | Op::LoadField { object: value, .. }
            | Op::HasField { object: value, .. }
            | Op::StoreGlobal { value, .. }
            | Op::MakeUnion { value, .. }
            | Op::UnionPayload { value, .. }
            | Op::InstanceOf { value, .. }
            | Op::CheckedCast { value, .. }
            | Op::Branch { cond: value, .. }
            | Op::Switch { value, .. }
            | Op::Throw(value)
            | Op::PromiseOf { promise: value, .. }
            | Op::ArrayOf { object: value, .. }
            | Op::Suspend { promise: value, .. } => each(&mut [value]),
            _ => {}
        }
    }
}

impl Inst {
    /// Every edge it leaves by, the unwind edge last.
    #[must_use]
    pub fn all_edges(&self) -> Vec<&Edge> {
        self.op.edges().into_iter().chain(&self.unwind).collect()
    }

    /// Every value it reads, the arguments of its edges included.
    #[must_use]
    pub fn uses(&self) -> Vec<Value> {
        let edges = self.all_edges();
        self.op.operands().into_iter().chain(edges.iter().flat_map(|e| e.args.iter().copied())).collect()
    }

    /// Replaces every value it reads, the arguments of its edges included, by what `map` gives for it.
    pub fn map_uses(&mut self, map: &impl Fn(Value) -> Value) {
        self.op.map_operands(map);
        for edge in self.all_edges_mut() {
            edge.args.iter_mut().for_each(|v| *v = map(*v));
        }
    }

    /// Every edge it leaves by, in the order of [`Inst::all_edges`].
    pub fn all_edges_mut(&mut self) -> Vec<&mut Edge> {
        let mut out: Vec<&mut Edge> = match &mut self.op {
            Op::Jump(edge)
            | Op::Begin { then: edge }
            | Op::Yield { then: edge, .. }
            | Op::Suspend { then: edge, .. } => {
                vec![edge]
            }
            Op::Branch { then, otherwise, .. } => vec![then, otherwise],
            Op::Switch { default, cases, .. } => {
                [default].into_iter().chain(cases.iter_mut().map(|(_, e)| e)).collect()
            }
            _ => Vec::new(),
        };
        out.extend(&mut self.unwind);
        out
    }
}
