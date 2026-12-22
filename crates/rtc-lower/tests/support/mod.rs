//! An interpreter of the IR for the tests: it runs what the lowering gives, so a program is checked by its result and
//! not only by its text.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, UnaryOp};
use rtc_ir::{Edge, Function, Op, Program, Type, Value};

/// A value at run time.
#[derive(Clone, Debug)]
pub enum Data {
    /// A field nothing has stored yet: the interpreter stops when something reads it.
    Zero,
    Unit,
    Int(i64),
    Float(f64),
    Text(String),
    Union(u32, Box<Data>),
    Object(Rc<RefCell<Vec<Data>>>),
    Closure(String, Option<Box<Data>>),
}

/// Why a program stopped: the name of the runtime function that threw, and its text.
pub type Thrown = (String, String);

/// A program that runs.
pub struct Machine<'p> {
    functions: HashMap<&'p str, (usize, &'p Function)>,
    program: &'p Program,
    globals: RefCell<HashMap<String, Data>>,
}

impl<'p> Machine<'p> {
    pub fn new(program: &'p Program) -> Self {
        let modules = program.modules.iter().enumerate();
        let functions = modules.flat_map(|(m, module)| module.functions.iter().map(move |f| (&*f.name, (m, f))));
        Self { functions: functions.collect(), program, globals: RefCell::default() }
    }

    /// Initializes the modules and calls `function`, which gives a string.
    pub fn run(&self, function: &str) -> Result<String, Thrown> {
        for initializer in &self.program.initializers {
            self.call(initializer, Vec::new())?;
        }
        match self.call(function, Vec::new())? {
            Data::Text(text) => Ok(text),
            other => panic!("the result is {other:?}"),
        }
    }

    fn call(&self, name: &str, args: Vec<Data>) -> Result<Data, Thrown> {
        let (module, function) = self.functions[name];
        let mut frame = Frame { machine: self, module, values: HashMap::new() };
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

enum Step {
    To(usize),
    Return(Data),
}

struct Frame<'m, 'p> {
    machine: &'m Machine<'p>,
    module: usize,
    values: HashMap<Value, Data>,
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
        let data = self.values[&value].clone();
        assert!(!matches!(data, Data::Zero), "{value} was never stored");
        data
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
        let Data::Text(text) = self.get(value) else { panic!("{value} is not a string") };
        text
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

    fn block(&mut self, function: &Function, block: usize) -> Result<Step, Thrown> {
        for inst in &function.blocks[block].insts {
            let value = match &inst.op {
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
                op => self.op(op)?,
            };
            if let Some(result) = inst.result {
                self.values.insert(result, value);
            }
        }
        panic!("block{block} has no terminator")
    }

    fn op(&mut self, op: &Op) -> Result<Data, Thrown> {
        Ok(match op {
            Op::Iconst { value, .. } => Data::Int(*value),
            Op::Fconst { bits, .. } => Data::Float(f64::from_bits(*bits)),
            Op::Strconst(text) => Data::Text(String::from_utf8(text.as_bytes().to_vec()).expect("a text")),
            Op::Null | Op::Undefined | Op::Breakpoint | Op::PreemptCheck => Data::Unit,
            Op::Binary { op, args } => self.binary(*op, *args),
            Op::Unary { op, arg } => self.unary(*op, *arg),
            Op::Convert { op, arg, .. } => match op {
                ConvertOp::ToInt => Data::Int(to_int32(self.float(*arg))),
                ConvertOp::Uext => Data::Int(self.int(*arg)),
                ConvertOp::Uitof => Data::Float(f64::from(u32_of(self.int(*arg)))),
                ConvertOp::Sitof => Data::Float(f64::from(i32_of(self.int(*arg)))),
                op => panic!("{op:?}"),
            },
            Op::Icmp { cond, args } => {
                let (a, b) = (self.int(args[0]), self.int(args[1]));
                Data::Int(i64::from(match cond {
                    IntCond::Eq => a == b,
                    IntCond::Slt => a < b,
                    IntCond::Sle => a <= b,
                    IntCond::Sgt => a > b,
                    IntCond::Sge => a >= b,
                    cond => panic!("{cond:?}"),
                }))
            }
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
            // A boolean is 0 or 1, and `~x` of a wider integer is the only other use.
            (UnaryOp::Bnot, Data::Int(value @ (0 | 1))) if self.is_boolean(arg) => Data::Int(1 - value),
            (UnaryOp::Bnot, Data::Int(value)) => Data::Int(!value),
            (UnaryOp::UnionTag, Data::Union(tag, _)) => Data::Int(i64::from(tag)),
            other => panic!("{other:?}"),
        }
    }

    /// Whether the instruction that defines `value` gives an `i1`.
    fn is_boolean(&self, value: Value) -> bool {
        let functions = &self.machine.program.modules[self.module].functions;
        let insts = functions.iter().flat_map(|f| &f.blocks).flat_map(|b| &b.insts);
        !insts.filter(|i| i.result == Some(value)).any(|i| matches!(i.op, Op::Convert { op: ConvertOp::ToInt, .. }))
    }

    fn binary(&self, op: BinaryOp, args: [Value; 2]) -> Data {
        match (self.get(args[0]), self.get(args[1])) {
            (Data::Float(a), Data::Float(b)) => Data::Float(match op {
                BinaryOp::Fadd => a + b,
                BinaryOp::Fsub => a - b,
                BinaryOp::Fmul => a * b,
                BinaryOp::Fdiv => a / b,
                BinaryOp::Frem => a % b,
                BinaryOp::Fpow => a.powf(b),
                op => panic!("{op:?}"),
            }),
            (Data::Int(a), Data::Int(b)) => Data::Int(match op {
                BinaryOp::Band => a & b,
                BinaryOp::Bor => a | b,
                BinaryOp::Bxor => a ^ b,
                BinaryOp::Ishl => i64::from(i32_of(a) << (b & 31)),
                BinaryOp::Sshr => i64::from(i32_of(a) >> (b & 31)),
                BinaryOp::Ushr => i64::from(u32_of(a) >> (b & 31)),
                op => panic!("{op:?}"),
            }),
            (Data::Text(a), Data::Text(b)) => Data::Int(match op {
                BinaryOp::Streq => i64::from(a == b),
                BinaryOp::Strcmp => a.encode_utf16().cmp(b.encode_utf16()) as i64,
                op => panic!("{op:?}"),
            }),
            other => panic!("{op:?} of {other:?}"),
        }
    }

    fn memory(&mut self, op: &Op) -> Result<Data, Thrown> {
        let module = &self.machine.program.modules[self.module];
        let object = |value: Value| {
            let Data::Object(fields) = self.get(value) else { panic!("{value} is not an object") };
            fields
        };
        Ok(match op {
            Op::Alloc { ty: Type::Struct(shape), .. } => {
                let fields = vec![Data::Zero; module.shapes[*shape as usize].fields.len()];
                Data::Object(Rc::new(RefCell::new(fields)))
            }
            Op::LoadField { object: value, field } => {
                let field = *field as usize;
                let data = object(*value).borrow()[field].clone();
                // A flag starts as false, as the allocation gives zeroed memory.
                if matches!(data, Data::Zero) { Data::Int(0) } else { data }
            }
            Op::StoreField { object: target, field, value, .. } => {
                object(*target).borrow_mut()[*field as usize] = self.get(*value);
                Data::Unit
            }
            Op::LoadGlobal(global) => {
                let globals = self.machine.globals.borrow();
                globals.get(&module.globals[*global as usize].name).cloned().unwrap_or(Data::Int(0))
            }
            Op::StoreGlobal { global, value } => {
                let name = module.globals[*global as usize].name.clone();
                self.machine.globals.borrow_mut().insert(name, self.get(*value));
                Data::Unit
            }
            Op::MakeUnion { member, value, .. } => Data::Union(*member, Box::new(self.get(*value))),
            Op::UnionPayload { value, member } => match self.get(*value) {
                Data::Union(held, data) if held == *member => *data,
                other => panic!("member {member} of {other:?}"),
            },
            Op::MakeClosure { function, env } => {
                Data::Closure(function.clone(), env.map(|env| Box::new(self.get(env))))
            }
            Op::Call { function, args } => self.machine.call(function, self.all(args))?,
            Op::CallIndirect { closure, args } => {
                let Data::Closure(function, env) = self.get(*closure) else { panic!("not a closure") };
                let env = env.map_or(Data::Unit, |env| *env);
                let args = [env].into_iter().chain(self.all(args)).collect();
                self.machine.call(&function, args)?
            }
            Op::CallRuntime { function, args } => return self.runtime(function, args),
            op => panic!("{op:?}"),
        })
    }

    fn runtime(&self, function: &str, args: &[Value]) -> Result<Data, Thrown> {
        Ok(match function {
            "rt_string_concat" => Data::Text(self.text(args[0]) + &self.text(args[1])),
            "rt_number_to_string" => Data::Text(number_text(self.float(args[0]))),
            "rt_string_to_number" => Data::Float(self.text(args[0]).parse().unwrap_or(f64::NAN)),
            "rt_tdz_fail" => return Err((function.to_owned(), self.text(args[0]))),
            "rt_null_assertion_fail" => return Err((function.to_owned(), String::new())),
            other => panic!("{other}"),
        })
    }
}

fn i32_of(value: i64) -> i32 {
    i32::try_from(value).expect("a 32-bit integer")
}

fn u32_of(value: i64) -> u32 {
    i32_of(value).cast_unsigned()
}
