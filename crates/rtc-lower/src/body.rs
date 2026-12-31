//! The body of a function while it is lowered: blocks whose instructions read and write variables, turned into SSA form
//! when the function is complete.

use std::collections::{HashMap, HashSet};

use rtc_ir::text::Wtf8;
use rtc_ir::{BlockId, Edge, Inst, Op, Param, Span, Type, Value};

use crate::locals::Named;
use crate::runtime;
use crate::ssa::{self, Finished};

/// A variable of the source that a function keeps in values: a local or a parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Var(pub usize);

/// One step of a block.
#[derive(Debug)]
pub(crate) enum Item {
    /// An instruction.
    Inst(Inst),
    /// Gives the value the variable has here.
    Get { var: Var, value: Value },
    /// Gives the variable a value.
    Set { var: Var, value: Value },
}

/// A block of the body.
#[derive(Debug, Default)]
pub(crate) struct Draft {
    pub params: Vec<Param>,
    pub items: Vec<Item>,
    /// Whether it comes after a value there is none of, or only a condition that never holds leads to it.
    is_dead: bool,
    /// Whether code that may run leads to it.
    is_entered: bool,
}

/// The body.
#[derive(Debug)]
pub(crate) struct Body {
    pub params: Vec<Param>,
    pub blocks: Vec<Draft>,
    /// The types of the variables.
    pub vars: Vec<Type>,
    /// The types of the values.
    pub types: Vec<Type>,
    current: usize,
    /// The arrays that this code makes, which are what they say.
    arrays: HashSet<Value>,
    /// The integers, of 64 bits and in the range where a `number` is exact, that some numbers are.
    wholes: HashMap<Value, Value>,
    /// The constants of type `number`.
    constants: HashMap<Value, f64>,
    /// The constants of type `string`.
    texts: HashMap<Value, Wtf8>,
    /// The place in the source of the next instructions.
    pub span: Span,
    /// The block that receives the errors of the next instructions; none when they leave the function.
    pub handler: Option<BlockId>,
    /// Whether a read of an array may throw, as [`rtc_ir::Module::reads_throw`] says.
    pub reads_throw: bool,
}

/// An edge without arguments.
pub(crate) fn to(block: BlockId) -> Edge {
    Edge { block, args: Vec::new() }
}

impl Body {
    /// An empty body whose place is `span`.
    pub fn new(span: Span) -> Self {
        let blocks = vec![Draft::default()];
        Self {
            params: Vec::new(),
            blocks,
            vars: Vec::new(),
            types: Vec::new(),
            current: 0,
            arrays: HashSet::new(),
            wholes: HashMap::new(),
            constants: HashMap::new(),
            texts: HashMap::new(),
            span,
            handler: None,
            reads_throw: false,
        }
    }

    /// A new value of type `ty`, which something has to define.
    pub fn new_value(&mut self, ty: Type) -> Value {
        self.types.push(ty);
        Value(ssa::index(self.types.len() - 1))
    }

    /// Adds a parameter to the function.
    pub fn param(&mut self, ty: Type) -> Value {
        let value = self.new_value(ty.clone());
        self.params.push(Param { value, ty });
        value
    }

    /// The types of the parameters of the function.
    pub fn param_types(&self) -> Vec<Type> {
        self.params.iter().map(|param| param.ty.clone()).collect()
    }

    /// The type of `value`.
    pub fn type_of(&self, value: Value) -> &Type {
        &self.types[value.0 as usize]
    }

    /// A new block, empty.
    pub fn block(&mut self) -> BlockId {
        self.blocks.push(Draft::default());
        BlockId(ssa::index(self.blocks.len() - 1))
    }

    /// Adds a parameter to `block`.
    pub fn block_param(&mut self, block: BlockId, ty: Type) -> Value {
        let value = self.new_value(ty.clone());
        self.blocks[block.0 as usize].params.push(Param { value, ty });
        value
    }

    /// Adds `value`, made before, as a parameter of `block`.
    pub fn take_param(&mut self, block: BlockId, value: Value) {
        let ty = self.type_of(value).clone();
        self.blocks[block.0 as usize].params.push(Param { value, ty });
    }

    /// The rest of the block comes after a value there is none of.
    pub fn kill(&mut self) {
        self.blocks[self.current].is_dead = true;
    }

    /// Whether the next instructions come after a value there is none of.
    pub fn is_dead(&self) -> bool {
        self.blocks[self.current].is_dead
    }

    /// Whether some path leads here.
    pub fn is_reached(&self) -> bool {
        !self.is_dead() && (self.current == 0 || self.blocks[self.current].is_entered)
    }

    /// The next instructions go to the end of `block`.
    pub fn go_to(&mut self, block: BlockId) {
        self.current = block.0 as usize;
    }

    /// Moves to the start of the function, after what defines `known`, the instructions that `block` has from `from` on.
    pub fn move_to_start(&mut self, (block, from): (BlockId, usize), known: Value) {
        let moved = self.blocks[block.0 as usize].items.split_off(from);
        let first = &mut self.blocks[0].items;
        let defines = |item: &Item| matches!(item, Item::Inst(inst) if inst.result == Some(known));
        let at = first.iter().position(defines).map_or(0, |at| at + 1);
        first.splice(at..at, moved);
    }

    /// The block that takes the next instructions, and how many it has.
    pub fn here(&self) -> (BlockId, usize) {
        (self.at(), self.blocks[self.current].items.len())
    }

    /// The instructions after `from`; none when they are not all in its block or read or write a variable.
    pub fn since(&self, (block, from): (BlockId, usize)) -> Option<Vec<&Inst>> {
        let items = self.blocks[self.current].items.get(from..).filter(|_| block == self.at())?;
        items.iter().map(|item| if let Item::Inst(inst) = item { Some(inst) } else { None }).collect()
    }

    /// Takes out the instructions that the block has from `from` on, which nothing else uses, and goes on there.
    pub fn cut(&mut self, (block, from): (BlockId, usize)) {
        self.go_to(block);
        self.blocks[self.current].items.truncate(from);
    }

    /// The block that takes the next instructions.
    pub fn at(&self) -> BlockId {
        BlockId(ssa::index(self.current))
    }

    fn push(&mut self, item: Item) {
        self.blocks[self.current].items.push(item);
    }

    fn inst(&mut self, result: Option<Value>, op: Op) {
        let span = self.span;
        let unwind = self.handler.filter(|_| self.can_throw(&op)).map(to);
        self.push(Item::Inst(Inst { result, op, unwind, span }));
    }

    /// Whether `op` can throw here: a write of an array may, when it is shown as one of another element or is a copy, and
    /// so may a read in a program with a list shown as one of fewer types. `array_reads` takes the edge away from those that
    /// cannot.
    fn can_throw(&self, op: &Op) -> bool {
        match op {
            Op::LoadElem { array, .. } => self.reads_throw && !self.arrays.contains(array),
            Op::StoreElem { array, .. } | Op::ArrayPush { array, .. } | Op::ArrayTruncate { array, .. } => {
                !self.arrays.contains(array)
            }
            op => runtime::can_throw(op),
        }
    }

    /// Adds an instruction that gives a value of type `ty`.
    pub fn emit(&mut self, op: Op, ty: Type) -> Value {
        let value = self.new_value(ty);
        if matches!(op, Op::Alloc { capacity: Some(_), .. }) {
            self.arrays.insert(value);
        }
        if let Op::Fconst { ty: Type::F64, bits } = op {
            self.constants.insert(value, f64::from_bits(bits));
        }
        if let Op::Strconst(text) = &op {
            self.texts.insert(value, text.clone());
        }
        self.inst(Some(value), op);
        value
    }

    /// Notes that a write into `array`, made here, may throw.
    pub fn lock(&mut self, array: Value) {
        self.arrays.remove(&array);
    }

    /// The value of `number`, when it is a constant.
    pub fn number_at(&self, number: Value) -> Option<f64> {
        self.constants.get(&number).copied()
    }

    /// The string of `text`, when it is a constant.
    pub fn text_at(&self, text: Value) -> Option<&Wtf8> {
        self.texts.get(&text)
    }

    /// Notes that `number` is the integer `whole`.
    pub fn is_whole(&mut self, number: Value, whole: Value) {
        self.wholes.insert(number, whole);
    }

    /// The integer that `number` is known to be.
    pub fn whole_of(&self, number: Value) -> Option<Value> {
        self.wholes.get(&number).copied()
    }

    /// Adds an instruction that gives `value`, made before.
    pub fn define(&mut self, value: Value, op: Op) {
        self.inst(Some(value), op);
    }

    /// Adds `inst` as it is.
    pub fn push_inst(&mut self, inst: Inst) {
        self.push(Item::Inst(inst));
    }

    /// Adds an instruction that gives no value.
    pub fn effect(&mut self, op: Op) {
        self.inst(None, op);
    }

    /// The same for a store in a tuple that may be shown as one of wider elements, which has no room for every value.
    pub fn checked_store(&mut self, op: Op) {
        let (span, unwind) = (self.span, self.handler.map(to));
        self.push(Item::Inst(Inst { result: None, op, unwind, span }));
    }

    /// Ends the current block. What is lowered after it goes to a block no path reaches, which the SSA form drops.
    pub fn end(&mut self, op: Op) {
        self.enter(&op);
        self.inst(None, op);
        let dead = self.block();
        self.go_to(dead);
    }

    /// Ends the current block with a jump to `block`.
    pub fn jump(&mut self, block: BlockId) {
        self.end(Op::Jump(to(block)));
    }

    /// Ends the current block with a jump to `block`, whose parameter takes `value`.
    pub fn jump_with(&mut self, block: BlockId, value: Value) {
        self.end(Op::Jump(Edge { block, args: vec![value] }));
    }

    /// Ends the current block with a branch on `cond`.
    pub fn branch(&mut self, cond: Value, then: BlockId, otherwise: BlockId) {
        self.end(Op::Branch { cond, then: to(then), otherwise: to(otherwise) });
    }

    /// Notes which blocks `op`, the end of the current one, leads to. One is dead while only dead code or the side that a
    /// constant never takes leads to it: the test of a generic function may have one answer for the types it is lowered
    /// with.
    fn enter(&mut self, op: &Op) {
        let never = match op {
            Op::Branch { cond, then, otherwise } => {
                self.constant(*cond).map(|holds| if holds { otherwise.block } else { then.block })
            }
            _ => None,
        };
        for edge in op.edges() {
            let may_run = !self.is_dead() && never != Some(edge.block);
            let target = &mut self.blocks[edge.block.0 as usize];
            target.is_entered |= may_run;
            target.is_dead = !target.is_entered;
        }
    }

    /// What the last instruction gives, when it is a constant that `value` names.
    fn constant(&self, value: Value) -> Option<bool> {
        match self.blocks[self.current].items.last()? {
            Item::Inst(Inst { result, op: Op::Iconst { value: held, .. }, .. }) if *result == Some(value) => {
                Some(*held != 0)
            }
            _ => None,
        }
    }

    /// A new variable of type `ty`, without a value.
    pub fn var(&mut self, ty: Type) -> Var {
        self.vars.push(ty);
        Var(self.vars.len() - 1)
    }

    /// The value of `var` here.
    pub fn get(&mut self, var: Var) -> Value {
        let value = self.new_value(self.vars[var.0].clone());
        self.push(Item::Get { var, value });
        value
    }

    /// Gives `var` a value.
    pub fn set(&mut self, var: Var, value: Value) {
        self.push(Item::Set { var, value });
    }

    /// The parameters, the places of the variables `named` and the blocks of the function in SSA form, or a variable read
    /// on a path that gives it no value.
    pub fn finish(self, named: &[Named]) -> Result<Finished, Var> {
        ssa::construct(self, named)
    }
}
