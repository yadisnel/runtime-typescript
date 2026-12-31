//! A deterministic generator of IR modules for the property tests: every declaration, every type and every
//! instruction, with random operands. The modules are well-formed text, not programs the verifier accepts.

use rt_types::Rng;
use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, Overflow, Region, UnaryOp};
use rtc_ir::text::Wtf8;
use rtc_ir::types::SIMPLE_TYPES;
use rtc_ir::{
    Block, BlockId, Constant, ConstantObject, Declaration, Edge, Field, Function, Global, InlinedCall, Inst, Item,
    Local, Module, Op, Param, RuntimeFunction, Shape, Signature, Slot, Span, Suspends, Type, Value, Vtable,
};

/// The names the generator draws: plain ones, one with each kind of character that needs quotes, and an empty one.
const NAMES: &[&str] = &["f", "src/a-b.ts#g", "a b", "\"q\\", "[Symbol.iterator]", "ñ", "line\nend", "-x", "7", ""];

/// The number of variants of [`Op`] that [`Gen::op`] draws from.
pub const OPS: usize = 47;
/// The number of the instruction of constant bytes.
const BYTES: usize = 43;
/// The number of the instruction of a constant object.
const CONSTANT: usize = 46;

/// The generator.
pub struct Gen {
    rng: Rng,
    next_value: u32,
    files: u64,
}

impl Gen {
    pub fn new(seed: u64) -> Self {
        Self { rng: Rng::new(seed), next_value: 0, files: 1 }
    }

    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.rng.below(items.len())].clone()
    }

    fn flag(&mut self) -> bool {
        self.rng.below(2) == 0
    }

    fn small(&mut self) -> u32 {
        self.rng.next_u32() % 100
    }

    fn many<T>(&mut self, mut item: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.rng.below(4)).map(|_| item(self)).collect()
    }

    fn maybe<T>(&mut self, item: impl FnOnce(&mut Self) -> T) -> Option<T> {
        self.flag().then(|| item(self))
    }

    fn name(&mut self) -> String {
        self.pick(NAMES).to_owned()
    }

    fn value(&mut self) -> Value {
        Value(self.small())
    }

    fn values(&mut self) -> Vec<Value> {
        self.many(Self::value)
    }

    fn pair(&mut self) -> [Value; 2] {
        [self.value(), self.value()]
    }

    fn ty(&mut self) -> Type {
        self.ty_at(0)
    }

    fn ty_at(&mut self, depth: usize) -> Type {
        let choice = if depth < 3 { self.rng.below(12) } else { 0 };
        match choice {
            1 => Type::Struct(self.small()),
            2 => Type::Union(self.small()),
            3 => Type::array(self.ty_at(depth + 1)),
            4 => Type::promise(self.ty_at(depth + 1)),
            5 => {
                let params = self.many(|g| g.ty_at(depth + 1));
                let has_list = matches!(params.last(), Some(Type::Array(_)));
                let signature = Signature::new(params, self.ty_at(depth + 1));
                let is_plain = signature.params.len() > usize::from(has_list);
                let signature = signature.with_rest(has_list && self.rng.below(2) == 0);
                Type::Closure(Box::new(signature.with_receiver(is_plain && self.rng.below(3) == 0)))
            }
            _ => self.pick(SIMPLE_TYPES).1,
        }
    }

    fn signature(&mut self) -> Signature {
        let signature = Signature::new(self.many(Self::ty), self.ty());
        let has_list = matches!(signature.params.last(), Some(Type::Array(_)));
        signature.with_rest(has_list && self.rng.below(2) == 0)
    }

    fn edge(&mut self) -> Edge {
        Edge { block: BlockId(self.small()), args: self.values() }
    }

    fn span(&mut self) -> Span {
        let file = u32::try_from(self.rng.range(0, self.files)).expect("a small number");
        Span { file, line: 1 + self.small(), column: 1 + self.small(), call: self.small() }
    }

    fn float_bits(&mut self) -> u64 {
        let special = [0.0, -0.0, 1.0, -2.5, 0.1, 1e300, 5e-324, f64::INFINITY, f64::NEG_INFINITY, f64::NAN];
        if self.flag() { self.pick(&special).to_bits() } else { self.rng.next_u64() }
    }

    fn single_bits(&mut self) -> u64 {
        let special = [0.0, -0.0, 0.1, 1e30, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
        u64::from(if self.flag() { self.pick(&special).to_bits() } else { self.rng.next_u32() })
    }

    fn string(&mut self) -> Wtf8 {
        let points = [0x61, 0x22, 0x5C, 0x0A, 0x0D, 0x09, 0x00, 0x7F, 0xE9, 0xD83D, 0xDE00, 0xFFFD, 0x1_F600, 0x3B];
        self.many(|g| g.pick(&points)).into_iter().collect()
    }

    fn item(&mut self) -> Item {
        match self.rng.below(11) {
            0 => Item::Absent,
            1 => Item::Null,
            2 => Item::Undefined,
            3 => Item::Int(self.rng.next_u64().cast_signed()),
            4 => Item::F32(u32::try_from(self.single_bits()).expect("32 bits")),
            5 => Item::F64(self.float_bits()),
            6 => Item::Str(self.string()),
            7 => Item::BigInt("-12".to_owned()),
            8 => Item::Object(self.small()),
            9 => Item::Decimal(u128::from(self.rng.next_u64()) << 64 | u128::from(self.rng.next_u64())),
            _ => Item::Member(self.small(), Box::new(self.item())),
        }
    }

    /// The instruction of number `which`, below [`OPS`].
    pub fn op(&mut self, which: usize) -> Op {
        match which {
            0 => Op::Iconst { ty: self.ty(), value: self.rng.next_u64().cast_signed() },
            1 => Op::Fconst { ty: Type::F64, bits: self.float_bits() },
            2 => Op::Fconst { ty: Type::F32, bits: self.single_bits() },
            3 => Op::Strconst(self.string()),
            4 => Op::Bigconst(self.pick(&["0", "-12", "340282366920938463463374607431768211456"]).to_owned()),
            5 => Op::Null,
            6 => Op::Undefined,
            7 if self.flag() => Op::IntOrNull {
                union: self.small(),
                op: self.pick(IntOp::ALL),
                unsigned: self.flag(),
                args: self.pair(),
            },
            7 => Op::Int {
                op: self.pick(IntOp::ALL),
                overflow: self.pick(Overflow::ALL),
                unsigned: self.flag(),
                args: self.pair(),
            },
            8 => Op::Binary { op: self.pick(BinaryOp::ALL), args: self.pair() },
            9 => Op::Unary { op: self.pick(UnaryOp::ALL), arg: self.value() },
            10 => Op::Convert { op: self.pick(ConvertOp::ALL), ty: self.ty(), arg: self.value() },
            11 => Op::Icmp { cond: self.pick(IntCond::ALL), args: self.pair() },
            12 => Op::Fcmp { cond: self.pick(FloatCond::ALL), args: self.pair() },
            13 => Op::Alloc { region: self.pick(Region::ALL), ty: self.ty(), capacity: self.maybe(Self::value) },
            BYTES => Op::Bytesconst(self.many(|g| g.rng.next_u32().to_le_bytes()[0])),
            CONSTANT => Op::LoadConstant(self.small()),
            _ => self.memory_op(which),
        }
    }

    fn memory_op(&mut self, which: usize) -> Op {
        let (object, value) = (self.value(), self.value());
        let (field, barrier) = (self.small(), self.flag());
        match which {
            14 => Op::LoadField { object, field },
            15 => Op::StoreField { object, field, value, barrier },
            16 => Op::HasField { object, field },
            17 if self.flag() => Op::LoadBytes { ty: self.ty(), big: barrier, array: object, at: value },
            18 if self.flag() => Op::StoreBytes { big: barrier, array: object, at: self.value(), value },
            17 => Op::LoadElem { array: object, index: value },
            18 => Op::StoreElem { array: object, index: self.value(), value, barrier },
            19 => Op::ArrayPush { array: object, value, barrier },
            20 => Op::LoadGlobal(field),
            21 => Op::StoreGlobal { global: field, value },
            22 => Op::MakeUnion { union: field, member: self.small(), value },
            23 => Op::UnionPayload { value, member: field },
            24 if self.maybe(Self::value).is_some() => Op::CheckedCast { value, shape: field },
            24 if self.flag() => Op::PromiseOwn,
            24 if self.flag() => Op::PromiseOf { promise: value, value: self.maybe(Self::name) },
            24 if self.flag() => Op::ArrayOf { object: value, element: self.name() },
            24 if self.flag() => Op::ShapeIndex { value, shapes: vec![field, 0] },
            24 => Op::InstanceOf { value, shape: field },
            25 if self.flag() => Op::BindClosure { closure: object, object: value },
            25 => Op::MakeClosure { function: self.name(), env: self.maybe(Self::value) },
            26 => Op::Call { function: self.name(), args: self.values() },
            27 => Op::CallIndirect { closure: object, args: self.values() },
            28 => Op::CallVirtual { object, slot: field, args: self.values() },
            29 => Op::CallRuntime { function: self.name(), args: self.values() },
            _ => self.control_op(which),
        }
    }

    fn control_op(&mut self, which: usize) -> Op {
        let value = self.value();
        match which {
            30 => Op::Jump(self.edge()),
            31 => Op::Branch { cond: value, then: self.edge(), otherwise: self.edge() },
            32 => {
                let default = self.edge();
                Op::Switch { value, default, cases: self.many(|g| (g.rng.next_u64().cast_signed(), g.edge())) }
            }
            33 => Op::Return(self.maybe(Self::value)),
            34 => Op::Throw(value),
            35 => Op::Unreachable,
            36 => Op::Suspend { promise: value, then: self.edge() },
            37 => Op::PromiseWait { promise: value, state: self.value(), resume: self.name() },
            38 => Op::PromiseNew { region: self.pick(&[Region::Heap, Region::Arena]), ty: self.ty() },
            39 => Op::PromiseResolve { promise: value, value: self.maybe(Self::value) },
            40 => Op::PromiseReject { promise: value, error: self.value() },
            41 => Op::PreemptCheck,
            42 => Op::Begin { then: self.edge() },
            43 => Op::Yield { value, tell: self.maybe(Self::value), then: self.edge() },
            _ => self.pick(&[Op::Safepoint, Op::Breakpoint]),
        }
    }

    fn inst(&mut self) -> Inst {
        let which = self.rng.below(OPS);
        let op = self.op(which);
        Inst {
            result: self.maybe(|g| {
                g.next_value += 1;
                Value(g.next_value)
            }),
            op,
            unwind: self.maybe(Self::edge),
            span: if self.flag() { self.span() } else { Span { file: 0, line: 1, column: 1, call: 0 } },
        }
    }

    fn params(&mut self) -> Vec<Param> {
        self.many(|g| Param { value: g.value(), ty: g.ty() })
    }

    fn function(&mut self) -> Function {
        let mut blocks =
            self.many(|g| Block { params: g.params(), insts: (0..g.rng.below(9)).map(|_| g.inst()).collect() });
        blocks.insert(0, Block { params: Vec::new(), insts: vec![self.inst()] });
        Function {
            name: self.name(),
            params: self.params(),
            ret: self.ty(),
            suspends: self.maybe(|g| {
                let mut region = || g.pick(&[Region::Heap, Region::Arena]);
                let (promise, state) = (region(), region());
                Suspends { promise: g.flag().then_some(promise), state }
            }),
            span: self.span(),
            inlined: self.many(|g| InlinedCall { function: g.name(), span: g.span(), at: g.span() }),
            locals: self.many(|g| Local {
                name: g.name(),
                value: g.value(),
                path: g.many(Self::small),
                call: g.small(),
            }),
            blocks,
        }
    }

    /// A module.
    pub fn module(&mut self) -> Module {
        self.files = 3;
        Module {
            name: self.name(),
            files: vec!["src/sum.ts".to_owned(), "dir (1)/x y.ts".to_owned(), "src/[id].ts".to_owned()],
            shapes: self.many(|g| Shape {
                name: g.name(),
                extends: g.maybe(Self::small),
                vtable: g.maybe(Self::small),
                fields: g.many(|g| Field { name: g.name(), ty: g.ty(), optional: g.flag() }),
            }),
            unions: self.many(|g| {
                let mut members = g.many(Self::ty);
                members.push(g.ty());
                members
            }),
            vtables: self.many(|g| Vtable {
                extends: g.maybe(Self::small),
                slots: g.many(|g| Slot { name: g.name(), signature: g.signature(), function: g.maybe(Self::name) }),
            }),
            constants: self
                .many(|g| Constant { objects: g.many(|g| ConstantObject { ty: g.ty(), items: g.many(Self::item) }) }),
            globals: self.many(|g| Global { name: g.name(), ty: g.ty(), external: g.flag() }),
            declarations: self.many(|g| Declaration { name: g.name(), signature: g.signature() }),
            runtime: self.many(|g| RuntimeFunction {
                name: g.name(),
                signature: g.signature(),
                safepoint: g.flag(),
                nothrow: g.flag(),
            }),
            functions: self.many(Self::function),
            reads_throw: self.flag(),
        }
    }

    /// A module of one function that holds `op`.
    pub fn module_of(op: Op) -> Module {
        let span = Span { file: 0, line: 1, column: 1, call: 0 };
        let inst = Inst { result: Some(Value(1)), op, unwind: None, span };
        Module {
            name: "m".to_owned(),
            files: vec!["m.ts".to_owned()],
            functions: vec![Function {
                name: "f".to_owned(),
                params: Vec::new(),
                ret: Type::Void,
                suspends: None,
                span,
                inlined: Vec::new(),
                locals: Vec::new(),
                blocks: vec![Block { params: Vec::new(), insts: vec![inst] }],
            }],
            ..Module::default()
        }
    }
}
