//! A function: its blocks, its values and the walk over its instructions.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

use rtc_codegen_common::backend::CodegenError;
use rtc_codegen_common::layout::{Part, ValueLayout};
use rtc_codegen_common::names::symbol;
use rtc_ir::cfg::Cfg;
use rtc_ir::typing::Typing;
use rtc_ir::{Edge, Function, Inst, Op, Type, Value};

use crate::module::{Machine, Memory, ModuleCx, RARE, machine};
use crate::text::{Ty, Val, global};

/// The scalars of a value.
pub(crate) type Parts = Vec<Val>;
pub(crate) type Codegen<T> = Result<T, CodegenError>;

/// The alignment of the objects and the buffers of a frame.
const SLOT_ALIGN: u32 = 16;

/// A block of LLVM, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Block(usize);

impl fmt::Display for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "b{}", self.0)
    }
}

/// A block on its way to text: LLVM writes its parameters as the values that come from each block that leads to it.
#[derive(Debug, Default)]
struct Body {
    params: Vec<Val>,
    /// The blocks that lead to it, with the arguments of each one.
    from: Vec<(Block, Parts)>,
    code: String,
}

/// A function on its way to LLVM IR.
pub(crate) struct FunctionCx<'f, 'm> {
    pub cx: &'f mut ModuleCx<'m>,
    pub ir: &'m Function,
    pub typing: Typing<'m>,
    values: Vec<Parts>,
    /// The LLVM block of each block of the IR.
    blocks: Vec<Block>,
    bodies: Vec<Body>,
    current: Block,
    /// The block that receives what the current instruction throws.
    pub unwind: Option<Edge>,
    /// The buffer of the result, when it is too large for registers.
    result: Option<Val>,
    /// The room of the frame, all of it at the start of the function.
    slots: String,
    buffers: HashMap<u32, Val>,
    next: u32,
    /// The number of the function in its module, its scope and the place of the current instruction.
    number: u32,
    scope: u32,
    location: u32,
}

impl FunctionCx<'_, '_> {
    pub fn error(&self, message: impl Into<String>) -> CodegenError {
        CodegenError::new(&*self.ir.name, message)
    }

    /// The type of a value.
    pub fn ty(&self, value: Value) -> Codegen<Type> {
        self.typing.of(value).cloned().map_err(|message| self.error(message))
    }

    /// The layout of the values of a type.
    pub fn layout(&self, ty: &Type) -> ValueLayout {
        ValueLayout::of(self.cx.ir, ty)
    }

    /// The scalars of a value.
    pub fn parts(&self, value: Value) -> Parts {
        self.values.get(value.0 as usize).cloned().unwrap_or_default()
    }

    /// The scalar of a value that has one.
    pub fn one(&self, value: Value) -> Val {
        self.values[value.0 as usize][0].clone()
    }

    fn define(&mut self, value: Value, parts: Parts) {
        let index = value.0 as usize;
        if self.values.len() <= index {
            self.values.resize(index + 1, Vec::new());
        }
        self.values[index] = parts;
    }

    fn name(&mut self, ty: Ty) -> Val {
        self.next += 1;
        Val::new(ty, format!("%v{}", self.next))
    }

    /// Adds an instruction that gives nothing.
    pub fn run(&mut self, text: fmt::Arguments<'_>) {
        let location = self.location;
        let _ = writeln!(self.bodies[self.current.0].code, "  {text}, !dbg !{location}");
    }

    /// Adds an instruction that gives a `ty`.
    pub fn give(&mut self, ty: Ty, text: fmt::Arguments<'_>) -> Val {
        let value = self.name(ty);
        self.run(format_args!("{} = {text}", value.bare()));
        value
    }

    /// Adds an instruction that gives several values at once, which only [`Self::part_of`] reads.
    pub fn give_all(&mut self, text: fmt::Arguments<'_>) -> String {
        self.next += 1;
        let name = format!("%v{}", self.next);
        self.run(format_args!("{name} = {text}"));
        name
    }

    /// The value at `at` of `several`, whose type is `all`.
    pub fn part_of(&mut self, ty: Ty, (all, several): (&str, &str), at: usize) -> Val {
        self.give(ty, format_args!("extractvalue {all} {several}, {at}"))
    }

    /// An operation on two values of one type, which gives another one of it.
    pub fn binary_op(&mut self, name: &str, a: &Val, b: &Val) -> Val {
        self.give(a.ty, format_args!("{name} {a}, {}", b.bare()))
    }

    /// Whether `a` and `b`, two integers, are as `condition` says.
    pub fn compare(&mut self, condition: &str, a: &Val, b: &Val) -> Val {
        self.give(Ty::I1, format_args!("icmp {condition} {a}, {}", b.bare()))
    }

    /// Whether `a` and the number `b` are as `condition` says.
    pub fn compare_with(&mut self, condition: &str, a: &Val, b: i64) -> Val {
        let b = Val::int(a.ty, b);
        self.compare(condition, a, &b)
    }

    /// A test as a `boolean` of the program.
    pub fn flag(&mut self, test: &Val) -> Val {
        self.cast("zext", test, Ty::I8)
    }

    pub fn select(&mut self, test: &Val, then: &Val, otherwise: &Val) -> Val {
        self.give(then.ty, format_args!("select {test}, {then}, {otherwise}"))
    }

    pub fn cast(&mut self, name: &str, value: &Val, to: Ty) -> Val {
        self.give(to, format_args!("{name} {value} to {to}"))
    }

    /// A call of a function of LLVM on values of one type, which gives another one of it.
    pub fn intrinsic(&mut self, name: &str, args: &[&Val]) -> Val {
        self.intrinsic_to(name, args[0].ty, args)
    }

    /// The same for one that gives a `to`; the name has the type of the result, and of the first argument when it is another.
    pub fn intrinsic_to(&mut self, name: &str, to: Ty, args: &[&Val]) -> Val {
        let own = |ty: Ty| match ty {
            Ty::F32 => "f32",
            Ty::F64 => "f64",
            other => other.name(),
        };
        let from = args[0].ty;
        let full = if from == to { format!("{name}.{}", own(to)) } else { format!("{name}.{}.{}", own(to), own(from)) };
        let types: Vec<&str> = args.iter().map(|arg| arg.ty.name()).collect();
        let types = types.join(", ");
        let function = self.cx.intrinsic(&full, || format!("{to} @{full}({types})"));
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        self.give(to, format_args!("call {to} {function}({})", args.join(", ")))
    }

    /// The address that a word holds.
    pub fn pointer(&mut self, word: &Val) -> Val {
        if word.ty == Ty::Ptr { word.clone() } else { self.cast("inttoptr", word, Ty::Ptr) }
    }

    /// The word that holds an address.
    pub fn word(&mut self, address: &Val) -> Val {
        if address.ty == Ty::Ptr { self.cast("ptrtoint", address, Ty::I64) } else { address.clone() }
    }

    /// The address `offset` bytes after `base`, a word or an address, in the same object.
    pub fn at(&mut self, base: &Val, offset: u32) -> Val {
        let base = self.pointer(base);
        if offset == 0 {
            return base;
        }
        self.give(Ty::Ptr, format_args!("getelementptr inbounds i8, {base}, i64 {offset}"))
    }

    /// Loads a `ty` that is `offset` bytes after `base`.
    pub fn load(&mut self, ty: Ty, (base, offset): (&Val, u32), kind: Memory) -> Val {
        let address = self.at(base, offset);
        let (align, kind) = (ty.bits() / 8, kind as u32);
        self.give(ty, format_args!("load {ty}, {address}, align {align}, !tbaa !{kind}"))
    }

    pub fn store(&mut self, value: &Val, (base, offset): (&Val, u32), kind: Memory) {
        let address = self.at(base, offset);
        let (align, kind) = (value.ty.bits() / 8, kind as u32);
        self.run(format_args!("store {value}, {address}, align {align}, !tbaa !{kind}"));
    }

    /// Loads a value from memory.
    pub fn load_value(&mut self, layout: &ValueLayout, (base, offset): (&Val, u32), kind: Memory) -> Parts {
        let load = |part: &Part| self.load(Ty::of(part.scalar), (base, offset + part.offset), kind);
        layout.parts.iter().map(load).collect()
    }

    /// Stores a value in memory.
    pub fn store_value(&mut self, layout: &ValueLayout, parts: &[Val], (base, offset): (&Val, u32), kind: Memory) {
        for (part, value) in layout.parts.iter().zip(parts) {
            self.store(value, (base, offset + part.offset), kind);
        }
    }

    /// The word with the address of new room in the frame.
    pub fn slot(&mut self, size: u32) -> Val {
        let address = self.name(Ty::Ptr);
        let _ = writeln!(self.slots, "  {} = alloca [{size} x i8], align {SLOT_ALIGN}", address.bare());
        self.word(&address)
    }

    /// The address of a buffer of the frame whose contents live until the next instruction.
    pub fn buffer(&mut self, size: u32) -> Val {
        if let Some(buffer) = self.buffers.get(&size) {
            return buffer.clone();
        }
        let address = self.name(Ty::Ptr);
        let _ = writeln!(self.slots, "  {} = alloca [{size} x i8], align {SLOT_ALIGN}", address.bare());
        self.buffers.insert(size, address.clone());
        address
    }

    pub fn block(&mut self) -> Block {
        self.bodies.push(Body::default());
        Block(self.bodies.len() - 1)
    }

    /// A new parameter of `block`.
    pub fn param(&mut self, block: Block, ty: Ty) -> Val {
        let value = self.name(ty);
        self.bodies[block.0].params.push(value.clone());
        value
    }

    pub fn go_on_in(&mut self, block: Block) {
        self.current = block;
    }

    /// Goes to `block` with `args`.
    pub fn go(&mut self, block: Block, args: Parts) {
        self.lead(block, args);
        self.run(format_args!("br label %{block}"));
    }

    /// Says that the current block leads to `block` with `args`; the instruction that goes there comes after.
    fn lead(&mut self, block: Block, args: Parts) {
        let from = self.current;
        self.bodies[block.0].from.push((from, args));
    }

    /// The block that a branch goes to: that of the edge, or one that takes the arguments there, since the two ways of a
    /// branch may lead to one block.
    fn way(&mut self, edge: &Edge) -> Block {
        let args = self.arguments(&edge.args);
        let from = self.current;
        let way = self.block();
        self.current = way;
        self.go(self.blocks[edge.block.0 as usize], args);
        self.current = from;
        way
    }

    /// Goes to one of two blocks, which take no arguments. `rare` is after the test when the first one hardly ever runs.
    pub fn branch(&mut self, test: &Val, then: Block, otherwise: Block, is_rare: bool) {
        self.lead(then, Vec::new());
        self.lead(otherwise, Vec::new());
        if is_rare {
            self.run(format_args!("br {test}, label %{then}, label %{otherwise}, {RARE}"));
        } else {
            self.run(format_args!("br {test}, label %{then}, label %{otherwise}"));
        }
    }

    /// Goes to the block of an edge, with `first` before its arguments.
    pub fn jump(&mut self, edge: &Edge, first: Option<Val>) {
        let args = first.into_iter().chain(self.arguments(&edge.args)).collect();
        self.go(self.blocks[edge.block.0 as usize], args);
    }

    /// The scalars of some values.
    pub fn arguments(&self, args: &[Value]) -> Parts {
        args.iter().flat_map(|arg| self.parts(*arg)).collect()
    }

    /// Runs `cold` in a block of its own when `test` holds, and goes on after it when it does not end.
    pub fn when(&mut self, test: &Val, cold: impl FnOnce(&mut Self) -> Codegen<()>) -> Codegen<()> {
        let (rare, next) = (self.block(), self.block());
        self.branch(test, rare, next, true);
        self.current = rare;
        cold(self)?;
        self.go(next, Vec::new());
        self.current = next;
        Ok(())
    }

    /// Ends the current block after a call that does not return, and goes on in a block that nothing leads to.
    pub fn never(&mut self) {
        self.run(format_args!("unreachable"));
        self.current = self.block();
    }

    /// Ends the process in a place that no program reaches.
    fn trap(&mut self) {
        let trap = self.cx.intrinsic("llvm.trap", || "void @llvm.trap()".to_owned());
        self.run(format_args!("call void {trap}()"));
        self.run(format_args!("unreachable"));
    }

    fn inst(&mut self, inst: &Inst) -> Codegen<()> {
        let ty = self.typing.check(inst).map_err(|message| self.error(message))?;
        self.location = self.cx.location(self.number, self.scope, inst.span);
        self.unwind.clone_from(&inst.unwind);
        if inst.op.is_terminator() {
            return self.terminator(&inst.op);
        }
        let parts = self.op(&inst.op, &ty)?;
        if let Some(result) = inst.result {
            self.typing.define(result, ty);
            self.define(result, parts);
        }
        Ok(())
    }

    fn terminator(&mut self, op: &Op) -> Codegen<()> {
        match op {
            Op::Jump(edge) => self.jump(edge, None),
            Op::Branch { cond, then, otherwise } => {
                let test = self.one(*cond);
                let test = self.compare_with("ne", &test, 0);
                let (then, otherwise) = (self.way(then), self.way(otherwise));
                self.branch(&test, then, otherwise, false);
            }
            Op::Switch { value, default, cases } => self.switch(*value, default, cases),
            Op::Return(value) => self.ret(*value),
            Op::Throw(error) => {
                let error = self.one(*error);
                match self.unwind.take() {
                    Some(edge) => self.jump(&edge, Some(error)),
                    None => self.throw(&error)?,
                }
            }
            Op::Unreachable => self.trap(),
            _ => return Err(self.error("the state machines of the `async` functions replace `suspend`")),
        }
        Ok(())
    }

    fn switch(&mut self, value: Value, default: &Edge, cases: &[(i64, Edge)]) {
        let value = self.one(value);
        let otherwise = self.way(default);
        self.lead(otherwise, Vec::new());
        let mut text = String::new();
        for (case, edge) in cases {
            let way = self.way(edge);
            self.lead(way, Vec::new());
            let _ = write!(text, " {}, label %{way}", Val::int(value.ty, *case));
        }
        self.run(format_args!("switch {value}, label %{otherwise} [{text} ]"));
    }

    fn ret(&mut self, value: Option<Value>) {
        let parts = value.map(|v| self.parts(v)).unwrap_or_default();
        if let Some(buffer) = self.result.clone() {
            let layout = self.layout(&self.ir.ret);
            self.store_value(&layout, &parts, (&buffer, 0), Memory::Frame);
            return self.run(format_args!("ret void"));
        }
        match parts.as_slice() {
            [] => self.run(format_args!("ret void")),
            [one] => self.run(format_args!("ret {one}")),
            several => {
                let types: Vec<&str> = several.iter().map(|part| part.ty.name()).collect();
                let all = format!("{{ {} }}", types.join(", "));
                let mut made = "poison".to_owned();
                for (at, part) in several.iter().enumerate() {
                    made = self.give_all(format_args!("insertvalue {all} {made}, {part}, {at}"));
                }
                self.run(format_args!("ret {all} {made}"));
            }
        }
    }

    /// Makes the blocks with their parameters and gives the function its own.
    fn start(&mut self, machine: &Machine) {
        for block in &self.ir.blocks {
            let made = self.block();
            for param in &block.params {
                let layout = self.layout(&param.ty);
                let parts = layout.parts.iter().map(|part| self.param(made, Ty::of(part.scalar))).collect();
                self.define(param.value, parts);
            }
            self.blocks.push(made);
        }
        let mut given = (0..).zip(&machine.params).map(|(at, ty)| Val::new(*ty, format!("%a{at}")));
        if self.cx.returns_in_memory(&self.ir.ret) {
            self.result = given.next();
        }
        for param in &self.ir.params {
            let count = self.layout(&param.ty).parts.len();
            let parts = given.by_ref().take(count).collect();
            self.define(param.value, parts);
        }
        self.go(self.blocks[0], Vec::new());
    }

    fn build(mut self, machine: &Machine) -> Codegen<()> {
        self.location = self.cx.location(self.number, self.scope, self.ir.span);
        self.start(machine);
        for block in Cfg::new(self.ir).blocks_in_order() {
            self.current = self.blocks[block];
            for inst in &self.ir.blocks[block].insts {
                self.inst(inst)?;
            }
        }
        let text = self.text(machine);
        self.cx.define(&text);
        Ok(())
    }

    /// The text of the function.
    fn text(&self, machine: &Machine) -> String {
        let params: Vec<String> =
            machine.params.iter().enumerate().map(|(at, ty)| format!("{} %a{at}", ty.param())).collect();
        let mut out = format!(
            "define hidden {} {}({}) #0 personality ptr @\"rt_personality\" !dbg !{} {{\n",
            machine.result(),
            global(&symbol(&self.ir.name)),
            params.join(", "),
            self.scope
        );
        for (at, body) in self.bodies.iter().enumerate() {
            // The blocks of the IR that nothing leads to have no code.
            if body.code.is_empty() {
                continue;
            }
            let _ = writeln!(out, "{}:", Block(at));
            for (place, param) in body.params.iter().enumerate() {
                write_param(&mut out, param, body, place);
            }
            if at == 0 {
                out.push_str(&self.slots);
            }
            out.push_str(&body.code);
        }
        out.push_str("}\n");
        out
    }
}

/// Writes the parameter `place` of a block: what it is after each block that leads there.
fn write_param(out: &mut String, param: &Val, body: &Body, place: usize) {
    let ty = param.ty;
    if body.from.is_empty() {
        let _ = writeln!(out, "  {} = select i1 true, {ty} poison, {ty} poison", param.bare());
        return;
    }
    let from: Vec<String> =
        body.from.iter().map(|(block, args)| format!("[ {}, %{block} ]", args[place].bare())).collect();
    let _ = writeln!(out, "  {} = phi {ty} {}", param.bare(), from.join(", "));
}

/// Writes `function`, the number `number` of its module, in the text of the module.
pub(crate) fn compile<'m>(cx: &mut ModuleCx<'m>, function: &'m Function, number: u32) -> Codegen<()> {
    if function.suspends.is_some() {
        return Err(CodegenError::new(
            &*function.name,
            "it is still `async`: the lowering makes its state machine first",
        ));
    }
    let machine = machine(cx.ir, &function.signature(), false);
    let scope = cx.scope(&function.name, number, function.span);
    let typing = Typing::new(cx.ir, function);
    let translation = FunctionCx {
        cx,
        ir: function,
        typing,
        values: Vec::new(),
        blocks: Vec::new(),
        // The first one is the entry.
        bodies: vec![Body::default()],
        current: Block(0),
        unwind: None,
        result: None,
        slots: String::new(),
        buffers: HashMap::new(),
        next: 0,
        number,
        scope,
        location: 0,
    };
    translation.build(&machine)
}
