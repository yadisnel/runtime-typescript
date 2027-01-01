//! An interpreter of the IR for the tests: it runs what the lowering gives, so a program is checked by its result and
//! not only by its text.

mod bytes;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::hash::BuildHasher;
use std::rc::Rc;

use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, Overflow, Region, UnaryOp};
use rtc_ir::typing::Typing;
use rtc_ir::{Constant, Edge, Function, Initializers, Item, Module, Op, Program, Shape, Type, Value};

/// A value at run time.
#[derive(Clone, Debug)]
pub enum Data {
    Unit,
    Int(i64),
    Float(f64),
    Text(String),
    Union(u32, Box<Data>),
    Object(Rc<Object>),
    Array(Rc<RefCell<Vec<Data>>>),
    Closure(String, Option<Box<Data>>),
    Promise(Rc<RefCell<Promise>>),
    /// A place of a frame, with the last object made there.
    Space(Rc<RefCell<Option<Rc<Object>>>>),
    /// The error of a runtime function.
    Failure(Box<Thrown>),
}

/// A promise: the type of its value, what it is settled with, and the functions that wait for it with their state.
#[derive(Debug, Default)]
pub struct Promise {
    of: String,
    settled: Option<Result<Data, Data>>,
    waiting: Vec<(String, Data)>,
    /// The list of what follows it while it stands for an object with a `then`.
    followers: Option<Data>,
}

/// An object: the names of its shape and of the shapes it extends, and its fields by name, since a cast shows it through
/// another shape that has a field at the same place.
#[derive(Debug)]
pub struct Object {
    shapes: Vec<String>,
    /// The functions of its vtable, by slot.
    vtable: Vec<Option<String>>,
    fields: RefCell<HashMap<String, Data>>,
}

/// Why a program stopped: the name of the runtime function that threw, and its text.
pub type Thrown = (String, String);

/// The elements of an array.
type Items = Rc<RefCell<Vec<Data>>>;

/// What leaves a function that does not return.
#[derive(Debug)]
enum Stop {
    /// The error of a runtime function.
    Failure(Thrown),
    /// An error object.
    Error(Data),
}

/// A program that runs.
pub struct Machine<'p> {
    functions: HashMap<&'p str, (usize, &'p Function)>,
    program: &'p Program,
    globals: RefCell<HashMap<String, Data>>,
    microtasks: RefCell<VecDeque<(String, Data)>>,
    stack_limit: Cell<i64>,
    /// The elements that each array lost when its length was cut, which stay in its buffer.
    cut: RefCell<HashMap<*const RefCell<Vec<Data>>, Vec<Data>>>,
    /// The arrays the program made, with the type of their elements, by their address.
    arrays: RefCell<HashMap<usize, (Items, String)>>,
}

impl<'p> Machine<'p> {
    pub fn new(program: &'p Program) -> Self {
        let modules = program.modules.iter().enumerate();
        let functions = modules.flat_map(|(m, module)| module.functions.iter().map(move |f| (&*f.name, (m, f))));
        Self {
            functions: functions.collect(),
            program,
            globals: RefCell::default(),
            microtasks: RefCell::default(),
            stack_limit: Cell::new(32),
            cut: RefCell::default(),
            arrays: RefCell::default(),
        }
    }

    /// Initializes the modules and calls `function`, which gives a string.
    pub fn run(&self, function: &str) -> Result<String, Thrown> {
        match &self.program.initializers {
            Initializers::Each(names) => names.iter().try_for_each(|name| self.start(name).map(drop))?,
            Initializers::Waiting(name) => {
                let started = self.start(name)?;
                self.microtasks();
                let Data::Promise(promise) = &started else { panic!("the start gives {started:?}") };
                let settled = matches!(promise.borrow().settled, Some(Ok(_)));
                assert!(settled, "the start ends with {started:?}");
            }
        }
        let result = self.start(function)?;
        self.microtasks();
        let result = match result {
            Data::Promise(promise) => match promise.borrow_mut().settled.take() {
                Some(Ok(value)) => value,
                Some(Err(Data::Failure(thrown))) => return Err(*thrown),
                other => panic!("the program ends with its promise {other:?}"),
            },
            result => result,
        };
        match result {
            Data::Text(text) => Ok(text),
            other => panic!("the result is {other:?}"),
        }
    }

    /// Runs the microtasks until there are none.
    fn microtasks(&self) {
        while let Some((resume, state)) = self.next_microtask() {
            self.call(&resume, vec![state]).map_err(|stop| panic!("a microtask gives {stop:?}")).ok();
        }
    }

    fn next_microtask(&self) -> Option<(String, Data)> {
        self.microtasks.borrow_mut().pop_front()
    }

    /// Settles a pending promise and queues what waits for it.
    fn settle(&self, promise: &RefCell<Promise>, with: Result<Data, Data>) {
        let mut promise = promise.borrow_mut();
        if promise.settled.is_none() {
            promise.settled = Some(with);
            promise.followers = None;
            self.microtasks.borrow_mut().extend(promise.waiting.drain(..));
        }
    }

    fn start(&self, function: &str) -> Result<Data, Thrown> {
        self.call(function, Vec::new()).map_err(|stop| match stop {
            Stop::Failure(thrown) => thrown,
            Stop::Error(error) => panic!("nothing caught {error:?}"),
        })
    }

    fn call(&self, name: &str, args: Vec<Data>) -> Result<Data, Stop> {
        let (module, function) = self.functions[name];
        let types = shapes_of(&self.program.modules[module], function);
        let scalars = Typing::new(&self.program.modules[module], function);
        let mut frame = Frame { machine: self, module, values: HashMap::new(), types: &types, scalars };
        frame.values.extend(function.params.iter().map(|p| p.value).zip(args));
        let mut block = 0;
        loop {
            match frame.block(function, block)? {
                Step::To(next) => block = next,
                Step::Return(value) => return Ok(value),
            }
        }
    }
}

/// The type of an object of the shape `shape` in the whole program, as the generators name it.
fn key(module: &Module, shape: u32) -> String {
    let shape = &module.shapes[shape as usize];
    let types: Vec<String> = shape.fields.iter().map(|field| module.identity(&field.ty)).collect();
    format!("{}{{{}}}", shape.name, types.join(","))
}

/// The type of each value of `function` that is an object with a shape.
fn shapes_of(module: &Module, function: &Function) -> HashMap<Value, Type> {
    let is_struct = |ty: &Type| matches!(ty, Type::Struct(_));
    let of_blocks = function.blocks.iter().flat_map(|b| &b.params);
    let params = function.params.iter().chain(of_blocks).map(|p| (p.value, p.ty.clone()));
    let mut types: HashMap<Value, Type> = params.filter(|(_, ty)| is_struct(ty)).collect();
    for inst in function.blocks.iter().flat_map(|b| &b.insts) {
        let ty = match &inst.op {
            Op::Alloc { ty, .. } | Op::Convert { ty, .. } => ty.clone(),
            Op::CheckedCast { shape, .. } => Type::Struct(*shape),
            Op::LoadField { object, field } => {
                let Some(Type::Struct(shape)) = types.get(object) else { continue };
                module.shapes[*shape as usize].fields[*field as usize].ty.clone()
            }
            _ => continue,
        };
        if let Some(value) = inst.result.filter(|_| is_struct(&ty)) {
            types.insert(value, ty);
        }
    }
    types
}

enum Step {
    To(usize),
    Return(Data),
}

struct Frame<'m, 'p> {
    machine: &'m Machine<'p>,
    module: usize,
    values: HashMap<Value, Data>,
    /// The types of the values that are objects with a shape.
    types: &'m HashMap<Value, Type>,
    /// The types of the values the instructions run so far gave.
    scalars: Typing<'m>,
}

/// The low `bits` of `value` as an integer without a sign.
fn unsigned(value: i64, bits: u32) -> i128 {
    i128::from(value) & ((1 << bits) - 1)
}

/// The low `bits` of `value`, the rest 0.
fn wrapped_bits(value: i64, bits: u32) -> u64 {
    value.cast_unsigned() & (u64::MAX >> (u64::BITS - bits))
}

/// The integer of `bits` with a sign that has the low bits of `value`.
fn wrapped(value: i128, bits: u32) -> i64 {
    let low = value & ((1 << bits) - 1);
    let value = if bits > 1 && low >> (bits - 1) == 1 { low - (1 << bits) } else { low };
    i64::try_from(value).expect("at most 64 bits")
}

/// `value` as `ty` holds it: with 24 bits of precision in an `f32`.
fn rounded(value: f64, ty: &Type) -> f64 {
    if *ty == Type::F32 { f64::from(value.to_string().parse::<f32>().expect("a number")) } else { value }
}

/// The value of the float type `ty` nearest to an integer.
fn nearest(value: i128, ty: &Type) -> f64 {
    if *ty == Type::F32 { f64::from(value.to_string().parse::<f32>().expect("a number")) } else { float_of(value) }
}

/// What a binary operator gives for two floats.
fn of_floats(op: BinaryOp, a: f64, b: f64) -> f64 {
    match op {
        BinaryOp::Fadd => a + b,
        BinaryOp::Fsub => a - b,
        BinaryOp::Fmul => a * b,
        BinaryOp::Fdiv => a / b,
        BinaryOp::Frem => a % b,
        BinaryOp::Fpow => a.powf(b),
        op => panic!("{op:?}"),
    }
}

/// The `ToInt32` of ECMAScript.
fn to_int32(value: f64) -> i64 {
    let modulus = 4_294_967_296.0;
    let int = if value.is_finite() { value.trunc().rem_euclid(modulus) } else { 0.0 };
    // The remainder is an integer below 2^32, so its text is its digits.
    let wide: i64 = format!("{int:.0}").parse().expect("an integer");
    if wide >= 1 << 31 { wide - (1 << 32) } else { wide }
}

/// The text of a number in the ranges the tests use, where it is the shortest decimal.
fn number_text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    format!("{}", if value == 0.0 { 0.0 } else { value })
}

impl Frame<'_, '_> {
    fn get(&self, value: Value) -> Data {
        self.values[&value].clone()
    }

    fn int(&self, value: Value) -> i64 {
        let Data::Int(int) = self.get(value) else { panic!("{value} is not an integer") };
        int
    }

    fn float(&self, value: Value) -> f64 {
        let Data::Float(float) = self.get(value) else { panic!("{value} is not a float") };
        float
    }

    fn text(&self, value: Value) -> String {
        text_in(&self.get(value))
    }

    fn all(&self, values: &[Value]) -> Vec<Data> {
        values.iter().map(|v| self.get(*v)).collect()
    }

    fn go(&mut self, function: &Function, edge: &Edge) -> Step {
        let block = edge.block.0 as usize;
        let args = self.all(&edge.args);
        self.values.extend(function.blocks[block].params.iter().map(|p| p.value).zip(args));
        Step::To(block)
    }

    /// Goes to the block of an unwind edge, whose first parameter is the error.
    fn catch(&mut self, function: &Function, edge: &Edge, stop: Stop) -> Step {
        let error = match stop {
            Stop::Failure(thrown) => Data::Failure(Box::new(thrown)),
            Stop::Error(error) => error,
        };
        let block = edge.block.0 as usize;
        let given = [error].into_iter().chain(self.all(&edge.args));
        self.values.extend(function.blocks[block].params.iter().map(|p| p.value).zip(given.collect::<Vec<_>>()));
        Step::To(block)
    }

    fn block(&mut self, function: &Function, block: usize) -> Result<Step, Stop> {
        for inst in &function.blocks[block].insts {
            let value = match &inst.op {
                Op::Throw(error) => Err(match self.get(*error) {
                    Data::Failure(thrown) => Stop::Failure(*thrown),
                    error => Stop::Error(error),
                }),
                Op::Jump(edge) => return Ok(self.go(function, edge)),
                Op::Branch { cond, then, otherwise } => {
                    let edge = if self.int(*cond) == 1 { then } else { otherwise };
                    return Ok(self.go(function, edge));
                }
                Op::Switch { value, default, cases } => {
                    let value = self.int(*value);
                    let edge = cases.iter().find(|(case, _)| *case == value).map_or(default, |(_, edge)| edge);
                    return Ok(self.go(function, edge));
                }
                Op::Return(value) => {
                    let value = value.map_or(Data::Unit, |v| self.get(v));
                    return Ok(Step::Return(value));
                }
                Op::Unreachable => panic!("@{} reached block{block}'s `unreachable`", function.name),
                op => self.op(op),
            };
            let value = match (value, &inst.unwind) {
                (Ok(value), _) => value,
                (Err(stop), Some(edge)) => return Ok(self.catch(function, edge, stop)),
                (Err(stop), None) => return Err(stop),
            };
            if let Some(result) = inst.result {
                let ty = self.scalars.check(inst).expect("an instruction with its types");
                self.scalars.define(result, ty);
                self.values.insert(result, value);
            }
        }
        panic!("block{block} has no terminator")
    }

    fn op(&mut self, op: &Op) -> Result<Data, Stop> {
        Ok(match op {
            Op::Iconst { value, .. } => Data::Int(*value),
            Op::Fconst { bits, .. } => Data::Float(f64::from_bits(*bits)),
            Op::Strconst(text) => Data::Text(String::from_utf8(text.as_bytes().to_vec()).expect("a text")),
            // The programs of the tests use small ones.
            Op::Bigconst(digits) => Data::Int(digits.parse().expect("an integer")),
            Op::Null | Op::Undefined | Op::Breakpoint | Op::PreemptCheck => Data::Unit,
            Op::Int { op, overflow, unsigned, args } => self.arithmetic(*op, *overflow, *unsigned, *args)?,
            Op::IntOrNull { union, op, unsigned, args } => self.or_null(*union, *op, *unsigned, *args),
            Op::Binary { op, args } => self.binary(*op, *args),
            Op::Unary { op, arg } => self.unary(*op, *arg),
            Op::Convert { op, ty, arg } => self.converted(*op, ty, *arg),
            Op::Icmp { cond: IntCond::Eq, args } if !matches!(self.get(args[0]), Data::Int(_)) => {
                Data::Int(i64::from(self.address(args[0]) == self.address(args[1])))
            }
            Op::Icmp { cond, args } => Data::Int(i64::from(self.ordered(*cond, *args))),
            Op::Fcmp { cond, args } => {
                let (a, b) = (self.float(args[0]), self.float(args[1]));
                Data::Int(i64::from(match cond {
                    FloatCond::Eq => a.partial_cmp(&b).is_some_and(std::cmp::Ordering::is_eq),
                    FloatCond::Lt => a < b,
                    FloatCond::Le => a <= b,
                    FloatCond::Gt => a > b,
                    FloatCond::Ge => a >= b,
                    cond @ FloatCond::Ne => panic!("{cond:?}"),
                }))
            }
            op => self.memory(op)?,
        })
    }

    fn unary(&self, op: UnaryOp, arg: Value) -> Data {
        match (op, self.get(arg)) {
            (UnaryOp::Fneg, Data::Float(value)) => Data::Float(-value),
            (UnaryOp::Fabs, Data::Float(value)) => Data::Float(value.abs()),
            (UnaryOp::Fsqrt, Data::Float(value)) => Data::Float(value.sqrt()),
            (UnaryOp::Ffloor, Data::Float(value)) => Data::Float(value.floor()),
            (UnaryOp::Fceil, Data::Float(value)) => Data::Float(value.ceil()),
            (UnaryOp::Fwhole, Data::Float(value)) => Data::Float(value.trunc()),
            (UnaryOp::Bnot, Data::Int(value)) if *self.ty(arg) == Type::I1 => Data::Int(1 - value),
            (UnaryOp::Bnot, Data::Int(value)) => Data::Int(!value),
            (UnaryOp::Popcnt, Data::Int(value)) => {
                Data::Int(i64::from(wrapped_bits(value, self.bits(arg)).count_ones()))
            }
            (UnaryOp::Clz, Data::Int(value)) => {
                let bits = self.bits(arg);
                Data::Int(i64::from(wrapped_bits(value, bits).leading_zeros() + bits - u64::BITS))
            }
            (UnaryOp::Ctz, Data::Int(value)) => {
                let bits = self.bits(arg);
                Data::Int(i64::from(wrapped_bits(value, bits).trailing_zeros().min(bits)))
            }
            (UnaryOp::Bswap, Data::Int(value)) => {
                let bits = self.bits(arg);
                Data::Int(wrapped(i128::from(value.swap_bytes().cast_unsigned() >> (i64::BITS - bits)), bits))
            }
            (UnaryOp::ArrayLen, Data::Array(items)) => Data::Int(int_of(items.borrow().len())),
            (UnaryOp::UnionTag, Data::Union(tag, _)) => Data::Int(i64::from(tag)),
            (UnaryOp::PromiseState, Data::Promise(promise)) => Data::Int(match promise.borrow().settled {
                None => 0,
                Some(Ok(_)) => 1,
                Some(Err(_)) => 2,
            }),
            (UnaryOp::PromiseValue | UnaryOp::PromiseReason, Data::Promise(promise)) => {
                let promise = promise.borrow();
                let (Ok(data) | Err(data)) = promise.settled.as_ref().expect("a settled promise");
                data.clone()
            }
            other => panic!("{other:?}"),
        }
    }

    /// The type of `value`.
    fn ty(&self, value: Value) -> &Type {
        self.scalars.of(value).expect("a value with a type")
    }

    fn bits(&self, value: Value) -> u32 {
        self.ty(value).int_bits().expect("an integer")
    }

    fn arithmetic(&self, op: IntOp, overflow: Overflow, is_unsigned: bool, args: [Value; 2]) -> Result<Data, Stop> {
        let bits = self.bits(args[0]);
        let read = |v: Value| if is_unsigned { unsigned(self.int(v), bits) } else { i128::from(self.int(v)) };
        let (a, b) = (read(args[0]), read(args[1]));
        if b == 0 && matches!(op, IntOp::Div | IntOp::Rem) {
            return Err(failure("ERR_DIV_ZERO", String::new()));
        }
        let exact = match op {
            IntOp::Add => a + b,
            IntOp::Sub => a - b,
            IntOp::Mul => a * b,
            IntOp::Div => a / b,
            IntOp::Rem => a % b,
        };
        let out = wrapped(exact, bits);
        let kept = if is_unsigned { unsigned(out, bits) } else { i128::from(out) };
        if kept != exact && overflow == Overflow::Checked {
            return Err(failure("ERR_INT_OVERFLOW", String::new()));
        }
        Ok(Data::Int(out))
    }

    fn or_null(&self, union: u32, op: IntOp, is_unsigned: bool, args: [Value; 2]) -> Data {
        let members = &self.machine.program.modules[self.module].unions[union as usize];
        let place = |is_null: bool| members.iter().position(|ty| (*ty == Type::Null) == is_null).expect("a member");
        let result = self.arithmetic(op, Overflow::Checked, is_unsigned, args);
        let (is_null, data) = result.map_or((true, Data::Unit), |data| (false, data));
        Data::Union(u32::try_from(place(is_null)).expect("a member"), Box::new(data))
    }

    fn converted(&self, op: ConvertOp, ty: &Type, arg: Value) -> Data {
        let bits = || ty.int_bits().expect("an integer type");
        match op {
            ConvertOp::ToInt => Data::Int(to_int32(self.float(arg))),
            ConvertOp::Uext => Data::Int(wrapped(unsigned(self.int(arg), self.bits(arg)), bits())),
            ConvertOp::Sext => Data::Int(self.int(arg)),
            ConvertOp::Trunc => Data::Int(wrapped(i128::from(self.int(arg)), bits())),
            ConvertOp::Uitof => Data::Float(nearest(unsigned(self.int(arg), self.bits(arg)), ty)),
            ConvertOp::Sitof => Data::Float(nearest(i128::from(self.int(arg)), ty)),
            ConvertOp::Ftosi => Data::Int(saturated(self.float(arg))),
            ConvertOp::Ftoui => {
                let digits = format!("{:.0}", self.float(arg).trunc());
                Data::Int(digits.parse::<u64>().expect("a whole number in range").cast_signed())
            }
            ConvertOp::Fext => Data::Float(self.float(arg)),
            ConvertOp::Ftrunc => Data::Float(rounded(self.float(arg), ty)),
            ConvertOp::Cast => match (self.get(arg), ty) {
                // The two words of a closure.
                (Data::Closure(_, env), Type::Ptr) => env.map_or(Data::Unit, |env| *env),
                (Data::Closure(function, _), Type::I64) => {
                    let hash = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default().hash_one(function);
                    Data::Int(hash.cast_signed())
                }
                (value, _) => value,
            },
        }
    }

    fn ordered(&self, cond: IntCond, args: [Value; 2]) -> bool {
        let bits = self.bits(args[0]);
        let (a, b) = (self.int(args[0]), self.int(args[1]));
        let (c, d) = (unsigned(a, bits), unsigned(b, bits));
        match cond {
            IntCond::Eq => a == b,
            IntCond::Ne => a != b,
            IntCond::Slt => a < b,
            IntCond::Sle => a <= b,
            IntCond::Sgt => a > b,
            IntCond::Sge => a >= b,
            IntCond::Ult => c < d,
            IntCond::Ule => c <= d,
            IntCond::Ugt => c > d,
            IntCond::Uge => c >= d,
        }
    }

    fn binary(&self, op: BinaryOp, args: [Value; 2]) -> Data {
        match (self.get(args[0]), self.get(args[1])) {
            (Data::Float(a), Data::Float(b)) => Data::Float(rounded(of_floats(op, a, b), self.ty(args[0]))),
            (Data::Int(a), Data::Int(b)) => {
                let bits = self.bits(args[0]);
                let count = unsigned(b, bits) % i128::from(bits);
                Data::Int(match op {
                    BinaryOp::Band => a & b,
                    BinaryOp::Bor => a | b,
                    BinaryOp::Bxor => a ^ b,
                    BinaryOp::Ishl => wrapped(i128::from(a) << count, bits),
                    BinaryOp::Sshr => a >> count,
                    BinaryOp::Ushr => wrapped(unsigned(a, bits) >> count, bits),
                    BinaryOp::Rotl => {
                        let a = unsigned(a, bits);
                        wrapped((a << count) | (a >> (i128::from(bits) - count)), bits)
                    }
                    op => panic!("{op:?}"),
                })
            }
            (Data::Text(a), Data::Text(b)) => Data::Int(match op {
                BinaryOp::Streq => i64::from(a == b),
                BinaryOp::Strcmp => a.encode_utf16().cmp(b.encode_utf16()) as i64,
                op => panic!("{op:?}"),
            }),
            other => panic!("{op:?} of {other:?}"),
        }
    }

    /// The identity of an object, an array or a promise.
    fn address(&self, value: Value) -> usize {
        match self.get(value) {
            Data::Object(object) => Rc::as_ptr(&object).addr(),
            Data::Array(items) => Rc::as_ptr(&items).addr(),
            Data::Promise(promise) => Rc::as_ptr(&promise).addr(),
            Data::Unit => 0,
            other => panic!("{other:?} has no identity"),
        }
    }

    /// The shape `value` is seen with: the one of the allocation or the cast that gives it, or else its own.
    fn shape(&self, value: Value) -> &Shape {
        let module = &self.machine.program.modules[self.module];
        let shapes = &module.shapes;
        if let Some(Type::Struct(shape)) = self.types.get(&value) {
            return &shapes[*shape as usize];
        }
        let Data::Object(object) = self.get(value) else { panic!("{value} is not an object") };
        (0..)
            .zip(shapes)
            .find(|(id, _)| key(module, *id) == object.shapes[0])
            .map(|(_, shape)| shape)
            .expect("the shape of the object")
    }

    /// The object `at` of `constant`, with those it holds.
    fn constant(&self, constant: &Constant, at: usize) -> Data {
        let made = &constant.objects[at];
        let items = made.items.iter().map(|item| self.item(constant, item));
        let Type::Struct(shape) = made.ty else {
            return Data::Array(Rc::new(RefCell::new(items.flatten().collect())));
        };
        let object = self.object(shape);
        let Data::Object(fields) = &object else { panic!("{object:?} is not an object") };
        let names = &self.machine.program.modules[self.module].shapes[shape as usize].fields;
        let present = names.iter().zip(items).filter_map(|(field, item)| Some((field.name.clone(), item?)));
        fields.fields.borrow_mut().extend(present);
        object
    }

    /// The value of a part of `constant`; none for a field that is absent.
    fn item(&self, constant: &Constant, item: &Item) -> Option<Data> {
        Some(match item {
            Item::Absent => return None,
            Item::Null | Item::Undefined => Data::Unit,
            Item::Int(value) => Data::Int(*value),
            Item::F32(bits) => Data::Float(f64::from(f32::from_bits(*bits))),
            Item::F64(bits) => Data::Float(f64::from_bits(*bits)),
            Item::Str(text) => Data::Text(String::from_utf8(text.as_bytes().to_vec()).expect("a text")),
            Item::Object(id) => self.constant(constant, *id as usize),
            Item::Member(member, value) => Data::Union(*member, Box::new(self.item(constant, value)?)),
            Item::BigInt(_) | Item::Decimal(_) => panic!("no program of the tests has one"),
        })
    }

    /// An object of the shape `shape`, without its fields.
    fn object(&self, shape: u32) -> Data {
        let module = &self.machine.program.modules[self.module];
        let mut shapes = Vec::new();
        let mut current = Some(shape);
        while let Some(shape) = current {
            shapes.push(key(module, shape));
            current = module.shapes[shape as usize].extends;
        }
        let vtable = module.shapes[shape as usize].vtable.map(|v| &module.vtables[v as usize].slots);
        let vtable = vtable.into_iter().flatten().map(|slot| slot.function.clone()).collect();
        Data::Object(Rc::new(Object { shapes, vtable, fields: RefCell::default() }))
    }

    fn global(&mut self, op: &Op) -> Data {
        let module = &self.machine.program.modules[self.module];
        match op {
            Op::LoadGlobal(global) => {
                let globals = self.machine.globals.borrow();
                globals.get(&module.globals[*global as usize].name).cloned().unwrap_or(Data::Int(0))
            }
            Op::StoreGlobal { global, value } => {
                let name = module.globals[*global as usize].name.clone();
                self.machine.globals.borrow_mut().insert(name, self.get(*value));
                Data::Unit
            }
            op => self.array(op),
        }
    }

    fn array(&mut self, op: &Op) -> Data {
        let items = |value: Value| {
            let Data::Array(items) = self.get(value) else { panic!("{value} is not an array") };
            items
        };
        let at = |index: Value| usize::try_from(self.int(index)).expect("an index");
        match op {
            Op::Alloc { capacity: Some(_), ty: Type::Array(element), .. } => {
                let array = Items::default();
                let element = self.machine.program.modules[self.module].identity(element);
                self.machine.arrays.borrow_mut().insert(Rc::as_ptr(&array).addr(), (Rc::clone(&array), element));
                Data::Array(array)
            }
            Op::ArrayOf { object, element } => {
                let arrays = self.machine.arrays.borrow();
                let is_of =
                    |array: &Items| arrays.get(&Rc::as_ptr(array).addr()).is_some_and(|(_, made)| made == element);
                Data::Int(i64::from(matches!(self.get(*object), Data::Array(array) if is_of(&array))))
            }
            Op::LoadElem { array, index } => {
                let (array, index) = (items(*array), at(*index));
                let held = array.borrow().get(index).cloned();
                held.unwrap_or_else(|| {
                    self.machine.cut.borrow()[&Rc::as_ptr(&array)][index - array.borrow().len()].clone()
                })
            }
            Op::StoreElem { array, index, value, .. } => {
                items(*array).borrow_mut()[at(*index)] = self.get(*value);
                Data::Unit
            }
            Op::LoadBytes { ty, big, array, at } => self.load_bytes(ty, *big, (*array, *at)),
            Op::StoreBytes { big, array, at, value } => self.store_bytes(*big, (*array, *at), *value),
            Op::ArrayPush { array, value, .. } => {
                items(*array).borrow_mut().push(self.get(*value));
                Data::Unit
            }
            Op::ArrayTruncate { array, length } => {
                let array = items(*array);
                let cut = array.borrow_mut().split_off(at(*length));
                self.machine.cut.borrow_mut().insert(Rc::as_ptr(&array), cut);
                Data::Unit
            }
            op => panic!("{op:?}"),
        }
    }

    /// A new object of `shape` in `place`. The object that was there is gone: reading one of its fields ends the test.
    fn placed(&mut self, shape: u32, place: Value) -> Data {
        let Data::Space(space) = self.get(place) else { panic!("{place} is not a place") };
        let made = self.object(shape);
        let Data::Object(new) = &made else { panic!("{made:?} is not an object") };
        if let Some(gone) = space.replace(Some(Rc::clone(new))) {
            gone.fields.borrow_mut().clear();
        }
        made
    }

    fn memory(&mut self, op: &Op) -> Result<Data, Stop> {
        let module = &self.machine.program.modules[self.module];
        let object = |value: Value| {
            let Data::Object(object) = self.get(value) else { panic!("{value} is not an object") };
            object
        };
        let name = |value: Value, field: u32| self.shape(value).fields[field as usize].name.clone();
        Ok(match op {
            Op::FrameSpace(_) => Data::Space(Rc::default()),
            Op::Alloc { region: Region::Place, ty: Type::Struct(shape), capacity: Some(place) } => {
                self.placed(*shape, *place)
            }
            Op::Alloc { ty: Type::Struct(shape), .. } => self.object(*shape),
            Op::LoadConstant(id) => self.constant(&module.constants[*id as usize], 0),
            Op::LoadField { object: value, field } => {
                let data = object(*value).fields.borrow().get(&name(*value, *field)).cloned();
                // A flag starts as false and the state of a state machine as 0: the allocation gives zeroed memory.
                let flag = matches!(self.shape(*value).fields[*field as usize].ty, Type::I1 | Type::I32);
                let data = data.unwrap_or_else(|| {
                    if flag { Data::Int(0) } else { panic!("{} was never stored", name(*value, *field)) }
                });
                read_as(module, &self.shape(*value).fields[*field as usize].ty, data)
            }
            Op::StoreField { object: target, field, value, .. } => {
                object(*target).fields.borrow_mut().insert(name(*target, *field), self.get(*value));
                Data::Unit
            }
            Op::HasField { object: value, field } => {
                Data::Int(i64::from(object(*value).fields.borrow().contains_key(&name(*value, *field))))
            }
            Op::InstanceOf { value, shape } => {
                let is_of =
                    matches!(self.get(*value), Data::Object(object) if object.shapes.contains(&key(module, *shape)));
                Data::Int(i64::from(is_of))
            }
            Op::ShapeIndex { value, shapes } => {
                let is_of = |shape: &u32| matches!(self.get(*value), Data::Object(object) if object.shapes.contains(&key(module, *shape)));
                let place = shapes.iter().position(is_of).unwrap_or(shapes.len());
                Data::Int(i64::try_from(place).expect("a place"))
            }
            Op::CheckedCast { value, shape } => {
                let name = &module.shapes[*shape as usize].name;
                match self.get(*value) {
                    Data::Object(object) if object.shapes.contains(&key(module, *shape)) => Data::Object(object),
                    error @ Data::Failure(_) if name == "@error.Error" => error,
                    _ => return Err(failure("rt_checked_cast_fail", name.clone())),
                }
            }
            op => return self.values(op),
        })
    }

    /// What the instructions of unions and closures give.
    fn values(&mut self, op: &Op) -> Result<Data, Stop> {
        Ok(match op {
            Op::MakeUnion { member, value, .. } => Data::Union(*member, Box::new(self.get(*value))),
            Op::UnionPayload { value, member } => match self.get(*value) {
                Data::Union(held, data) if held == *member => *data,
                other => panic!("member {member} of {other:?}"),
            },
            Op::MakeClosure { function, env } => {
                Data::Closure(function.clone(), env.map(|env| Box::new(self.get(env))))
            }
            Op::BindClosure { closure, object } => match self.get(*closure) {
                Data::Closure(function, None) => Data::Closure(function, Some(Box::new(self.get(*object)))),
                closure => closure,
            },
            op => return self.calls(op),
        })
    }

    fn calls(&mut self, op: &Op) -> Result<Data, Stop> {
        Ok(match op {
            Op::Call { function, args } => self.machine.call(function, self.all(args))?,
            Op::CallVirtual { object: receiver, slot, args } => {
                let Data::Object(object) = self.get(*receiver) else { panic!("{receiver} is not an object") };
                let function = object.vtable[*slot as usize].clone().expect("a function in the slot");
                let args = [*receiver].iter().chain(args).map(|v| self.get(*v)).collect();
                self.machine.call(&function, args)?
            }
            Op::CallIndirect { closure, args } => {
                let Data::Closure(function, env) = self.get(*closure) else { panic!("not a closure") };
                let env = env.map_or(Data::Unit, |env| *env);
                let args = [env].into_iter().chain(self.all(args)).collect();
                self.machine.call(&function, args)?
            }
            Op::CallRuntime { function, args } => return self.runtime(function, args),
            op @ (Op::PromiseNew { .. }
            | Op::PromiseOf { .. }
            | Op::PromiseResolve { .. }
            | Op::PromiseReject { .. }
            | Op::PromiseWait { .. }) => self.promises(op),
            op => self.global(op),
        })
    }

    fn promise(&self, value: Value) -> Rc<RefCell<Promise>> {
        let Data::Promise(promise) = self.get(value) else { panic!("{value} is not a promise") };
        promise
    }

    fn promises(&self, op: &Op) -> Data {
        match op {
            Op::PromiseNew { ty, .. } => {
                let promise =
                    Promise { of: self.machine.program.modules[self.module].identity(ty), ..Promise::default() };
                return Data::Promise(Rc::new(RefCell::new(promise)));
            }
            Op::PromiseOf { promise, value } => {
                let Data::Promise(promise) = self.get(*promise) else { return Data::Int(0) };
                let is_one = value.as_ref().is_none_or(|value| promise.borrow().of == *value);
                return Data::Int(i64::from(is_one));
            }
            Op::PromiseResolve { promise, value } => {
                let value = value.map_or(Data::Unit, |value| self.get(value));
                self.machine.settle(&self.promise(*promise), Ok(value));
            }
            Op::PromiseReject { promise, error } => {
                self.machine.settle(&self.promise(*promise), Err(self.get(*error)));
            }
            Op::PromiseWait { promise, state, resume } => {
                let task = (resume.clone(), self.get(*state));
                let promise = self.promise(*promise);
                let is_settled = promise.borrow().settled.is_some();
                if is_settled {
                    self.machine.microtasks.borrow_mut().push_back(task);
                } else {
                    promise.borrow_mut().waiting.push(task);
                }
            }
            op => panic!("{op:?}"),
        }
        Data::Unit
    }

    fn runtime(&self, function: &str, args: &[Value]) -> Result<Data, Stop> {
        Ok(match function {
            "rt_string_concat" | "rt_string_build" => Data::Text(self.text(args[0]) + &self.text(args[1])),
            "rt_string_join" => {
                let Data::Array(parts) = self.get(args[0]) else { panic!("{} is not an array", args[0]) };
                let parts: Vec<String> = parts.borrow().iter().map(text_in).collect();
                Data::Text(parts.join(&self.text(args[1])))
            }
            "rt_string_built" => Data::Text(self.text(args[0])),
            "rt_number_to_string" => Data::Text(number_text(self.float(args[0]))),
            "rt_integer_to_string" | "rt_bigint_to_string" => Data::Text(self.int(args[0]).to_string()),
            "rt_string_to_number" => Data::Float(self.text(args[0]).parse().unwrap_or(f64::NAN)),
            "rt_hash_secret" => Data::Int(0),
            "rt_string_hash" => {
                let join = |hash: i64, byte: u8| (hash * 31 + i64::from(byte)) & i64::from(i32::MAX);
                Data::Int(self.text(args[0]).bytes().fold(0, join))
            }
            // The texts of these programs have one unit per code point.
            "rt_string_length" => Data::Int(int_of(self.text(args[0]).chars().count())),
            "rt_string_char_at" => {
                let at = usize::try_from(self.int(args[1])).expect("an index");
                Data::Text(self.text(args[0]).chars().skip(at).take(1).collect())
            }
            "rt_string_next" => {
                let symbol = symbol_at(&self.text(args[0]), self.int(args[1]));
                Data::Int(symbol.map_or(-1, |symbol| self.int(args[1]) + int_of(symbol.len_utf8())))
            }
            "rt_string_symbol" => {
                Data::Text(symbol_at(&self.text(args[0]), self.int(args[1])).expect("a code point").to_string())
            }
            "rt_tdz_fail" | "rt_property_type_fail" | "rt_cast_fail" => {
                return Err(failure(function, self.text(args[0])));
            }
            "rt_index_gap_fail" => {
                return Err(failure(function, format!("{} {}", self.float(args[0]), self.int(args[1]))));
            }
            // Nothing of these programs writes into a frozen object.
            "rt_error_capture" | "rt_stack_check" | "rt_object_freeze" => Data::Unit,
            "rt_null_assertion_fail" => return Err(failure(function, String::new())),
            name if name.starts_with("rt_bigint_") => self.about_bigint(name, args),
            other => self.about_object(other, args),
        })
    }

    /// The functions of `bigint`, whose values have 64 bits here.
    fn about_bigint(&self, function: &str, args: &[Value]) -> Data {
        match function {
            "rt_bigint_from_string" => Data::Int(self.text(args[0]).parse().expect("an integer of 64 bits")),
            "rt_bigint_compare_number" => {
                let (a, b) = (float_of(i128::from(self.int(args[0]))), self.float(args[1]));
                Data::Float(a.partial_cmp(&b).map_or(f64::NAN, |order| f64::from(order as i8)))
            }
            // `-value` or, with a first argument that is not 0, `~value`.
            "rt_bigint_unary" if self.int(args[0]) == 0 => Data::Int(-self.int(args[2])),
            "rt_bigint_unary" => Data::Int(!self.int(args[2])),
            // The programs of the corpus only add (0) and subtract (1).
            "rt_bigint_binary" => {
                let (left, right) = (self.int(args[1]), self.int(args[2]));
                Data::Int(match self.int(args[0]) {
                    0 => left + right,
                    1 => left - right,
                    other => panic!("the operator {other} of rt_bigint_binary"),
                })
            }
            "rt_bigint_compare" => Data::Int(self.int(args[0]).cmp(&self.int(args[1])) as i64),
            other => panic!("{other} is not a function of the corpus"),
        }
    }

    /// The functions that ask an object what it is.
    fn about_object(&self, function: &str, args: &[Value]) -> Data {
        match function {
            "rt_error_stack_limit" => Data::Int(self.machine.stack_limit.get()),
            "rt_error_set_stack_limit" => {
                self.machine.stack_limit.set(self.int(args[0]));
                Data::Unit
            }
            // The first line: there are no frames here.
            "rt_error_stack" => {
                let Data::Object(error) = self.get(args[0]) else { panic!("{} is not an error", args[0]) };
                let fields = error.fields.borrow();
                let [name, message] = ["name", "message"].map(|field| text_in(&fields[field]));
                Data::Text(if message.is_empty() { name } else { format!("{name}: {message}") })
            }
            // There is only one place for the objects here, and no program writes into an array that is locked.
            "rt_array_kept" | "rt_array_write_check" => self.get(args[0]),
            "rt_array_lock" => Data::Unit,
            "rt_list_length" => Data::Int(match self.get(args[0]) {
                Data::Array(items) => int_of(items.borrow().len()),
                Data::Object(object) if object.shapes.iter().any(|shape| shape.starts_with("@tuple.")) => {
                    int_of(object.fields.borrow().len())
                }
                _ => -1,
            }),
            "rt_promise_adopt" => {
                self.promise(args[0]).borrow_mut().followers = Some(self.get(args[1]));
                Data::Unit
            }
            "rt_promise_followers" => self.promise(args[0]).borrow().followers.clone().unwrap_or(Data::Unit),
            "rt_value_is_array" => Data::Int(i64::from(match self.get(args[0]) {
                Data::Array(_) => true,
                Data::Object(object) => object.shapes.iter().any(|shape| shape.starts_with("@tuple.")),
                _ => false,
            })),
            "rt_object_is_made" => Data::Int(i64::from(matches!(self.get(args[0]), Data::Object(_)))),
            other => panic!("{other}"),
        }
    }
}

/// `data`, a text that a shape keeps as a `str`, read with a shape of the same layout that has a union there.
fn read_as(module: &Module, ty: &Type, data: Data) -> Data {
    let (Type::Union(union), Data::Text(_)) = (ty, &data) else { return data };
    let member = module.unions[*union as usize].iter().position(|member| *member == Type::Str).expect("a `str`");
    Data::Union(u32::try_from(member).expect("a member"), Box::new(data))
}

fn text_in(data: &Data) -> String {
    let Data::Text(text) = data else { panic!("{data:?} is not a string") };
    text.clone()
}

fn failure(function: &str, given: String) -> Stop {
    Stop::Failure((function.to_owned(), given))
}

/// The code point of `text` at the byte `offset`.
fn symbol_at(text: &str, offset: i64) -> Option<char> {
    text[usize::try_from(offset).expect("an offset")..].chars().next()
}

/// An integer of the tests as a float: a length, an index or a 32-bit value.
fn float_of(value: i128) -> f64 {
    value.to_string().parse().expect("a number")
}

fn int_of(value: usize) -> i64 {
    i64::try_from(value).expect("a length")
}

/// The integer below `value`, 0 for a NaN, within the 64-bit range.
fn saturated(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    let digits = format!("{:.0}", value.trunc());
    digits.parse().unwrap_or(if value < 0.0 { i64::MIN } else { i64::MAX })
}
