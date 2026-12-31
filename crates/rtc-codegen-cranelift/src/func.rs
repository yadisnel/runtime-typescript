//! A function: its blocks, its values and the walk over its instructions.

use std::collections::{HashMap, HashSet};

use rtc_codegen_common::backend::{BuildMode, CodegenError};
use rtc_codegen_common::dwarf::Variable;
use rtc_codegen_common::layout::{Part, Scalar, ValueLayout};
use rtc_codegen_common::lsda::{self, CallSite};
use rtc_codegen_common::rt_lines::{FunctionLines, Row};
use rtc_cranelift::frontend::{FunctionBuilder, FunctionBuilderContext, Switch};
use rtc_cranelift::ir::{
    self, BlockArg, ExtFuncData, GlobalValueData, InstBuilder, MemFlagsData, SourceLoc, StackSlot, StackSlotData,
    StackSlotKind, TrapCode, UserFuncName, ValueLabel, types,
};
use rtc_cranelift::module::{DataId, FuncId, Module as _};
use rtc_cranelift::{Context, MachBufferFinalized, MachExceptionHandler};
use rtc_ir::cfg::Cfg;
use rtc_ir::inst::ConvertOp;
use rtc_ir::typing::Typing;
use rtc_ir::{Edge, Function, Inst, Op, Span, Type, Value};

use crate::object::{At as _, ModuleCx, clif};
use crate::variables;

/// The scalars of a value.
pub(crate) type Parts = Vec<ir::Value>;
pub(crate) type Codegen<T> = Result<T, CodegenError>;

/// The alignment of the objects and the buffers of a frame, as a shift.
const SLOT_ALIGN: u8 = 4;

/// A value that holds a variable.
pub(crate) struct Named {
    pub value: Value,
    pub ty: Type,
    /// The type of the object it points to, when the code made it an object of any type here.
    pub object: Option<Type>,
    /// The label of its first scalar.
    pub first: u32,
    /// The place of the frame that has the object it points to, when no other object uses that place, and the number of
    /// the place of the source that only the store of its header has. The value has no label then: the code has the
    /// address in no register when each access adds the offset to the one of the frame, and the optimizer joins the
    /// headers of two objects of one type.
    pub slot: Option<(StackSlot, u32)>,
}

/// A function on its way to Cranelift IR.
pub(crate) struct FunctionCx<'f, 'm> {
    pub cx: &'f mut ModuleCx<'m>,
    pub b: FunctionBuilder<'f>,
    pub ir: &'m Function,
    pub typing: Typing<'m>,
    values: Vec<Parts>,
    blocks: Vec<ir::Block>,
    /// The block that receives what the current instruction throws.
    pub unwind: Option<Edge>,
    /// The buffer of the result, when it is too large for registers.
    result: Option<ir::Value>,
    callees: HashMap<FuncId, ir::FuncRef>,
    addresses: HashMap<DataId, ir::GlobalValue>,
    buffers: HashMap<u32, StackSlot>,
    /// The tag of the optional value that each index of a member came from, and the tag of each member.
    pub optional_tags: HashMap<ir::Value, (ir::Value, Vec<i64>)>,
    /// The values that hold variables.
    variables: HashSet<Value>,
    /// The operand of each cast to an object of any type.
    casts: HashMap<Value, Value>,
    /// The place of the frame of each object that has one for itself, by its address, and the number of the place of
    /// the source of the store of its header.
    pub in_frame: HashMap<ir::Value, (StackSlot, u32)>,
    /// Those with a definition.
    named: Vec<Named>,
    labels: u32,
}

/// The trap of a place no program reaches.
pub(crate) fn unreachable() -> TrapCode {
    TrapCode::unwrap_user(1)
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
    pub fn one(&self, value: Value) -> ir::Value {
        self.values[value.0 as usize][0]
    }

    fn define(&mut self, value: Value, parts: Parts) {
        let index = value.0 as usize;
        if self.values.len() <= index {
            self.values.resize(index + 1, Vec::new());
        }
        if self.variables.contains(&value) {
            self.label(value, &parts);
        }
        self.values[index] = parts;
    }

    /// Follows the scalars of a value that holds a variable, so that the debugger knows where they are.
    fn label(&mut self, value: Value, parts: &[ir::Value]) {
        let Ok(ty) = self.typing.of(value).cloned() else { return };
        let object = if ty == Type::Ptr { self.object_of(value) } else { None };
        let slot = if let [address] = parts { self.in_frame.get(address).copied() } else { None };
        self.named.push(Named { value, ty, object, first: self.labels, slot });
        if slot.is_some() {
            return;
        }
        for part in parts {
            self.b.set_val_label(*part, ValueLabel::from_u32(self.labels));
            self.labels += 1;
        }
    }

    /// The type of the object that `value`, an object of any type, was before its casts.
    fn object_of(&self, value: Value) -> Option<Type> {
        let steps = std::iter::successors(self.casts.get(&value), |from| self.casts.get(*from));
        let known = steps.filter_map(|from| self.typing.of(*from).ok()).find(|ty| **ty != Type::Ptr)?;
        matches!(known, Type::Struct(_) | Type::Array(_) | Type::Promise(_) | Type::Str).then(|| known.clone())
    }

    /// The Cranelift block of an edge, with its arguments after `first`.
    pub fn edge(&self, edge: &Edge, first: Option<ir::Value>) -> (ir::Block, Vec<BlockArg>) {
        let args = edge.args.iter().flat_map(|v| self.parts(*v));
        (self.blocks[edge.block.0 as usize], first.into_iter().chain(args).map(BlockArg::from).collect())
    }

    /// Goes to the block of an edge.
    pub fn jump(&mut self, edge: &Edge, first: Option<ir::Value>) {
        let (block, args) = self.edge(edge, first);
        self.b.ins().jump(block, &args);
    }

    /// Runs `cold` in a block of its own when `condition` holds, and goes on after it when it does not end.
    pub fn when(&mut self, condition: ir::Value, cold: impl FnOnce(&mut Self) -> Codegen<()>) -> Codegen<()> {
        let (rare, next) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(rare);
        self.b.ins().brif(condition, rare, &[], next, &[]);
        self.b.switch_to_block(rare);
        cold(self)?;
        self.b.ins().jump(next, &[]);
        self.b.switch_to_block(next);
        Ok(())
    }

    /// Ends the current block in a place no program reaches, and goes on in a block that nothing leads to.
    pub fn never(&mut self) {
        self.b.ins().trap(unreachable());
        let next = self.b.create_block();
        self.b.switch_to_block(next);
    }

    pub fn load(&mut self, part: Part, address: ir::Value, offset: u32) -> ir::Value {
        let offset = i32::try_from(offset + part.offset).unwrap_or(i32::MAX);
        self.b.ins().load(clif(part.scalar), MemFlagsData::trusted(), address, offset)
    }

    /// Loads a value from memory.
    pub fn load_value(&mut self, layout: &ValueLayout, address: ir::Value, offset: u32) -> Parts {
        layout.parts.iter().map(|part| self.load(*part, address, offset)).collect()
    }

    /// Stores a value in memory.
    pub fn store_value(&mut self, layout: &ValueLayout, parts: &[ir::Value], address: ir::Value, offset: u32) {
        for (part, value) in layout.parts.iter().zip(parts) {
            let offset = i32::try_from(offset + part.offset).unwrap_or(i32::MAX);
            self.b.ins().store(MemFlagsData::trusted(), *value, address, offset);
        }
    }

    /// New room in the frame, with its address.
    pub fn slot(&mut self, size: u32) -> (StackSlot, ir::Value) {
        let slot = self.b.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, size, SLOT_ALIGN));
        (slot, self.b.ins().stack_addr(types::I64, slot, 0))
    }

    /// The address of a buffer of the frame whose contents live until the next instruction.
    pub fn buffer(&mut self, size: u32) -> ir::Value {
        let data = StackSlotData::new(StackSlotKind::ExplicitSlot, size, SLOT_ALIGN);
        let slot = *self.buffers.entry(size).or_insert_with(|| self.b.create_sized_stack_slot(data));
        self.b.ins().stack_addr(types::I64, slot, 0)
    }

    /// The reference of a function; the executable is one file, so its functions are at a known distance.
    pub fn callee(&mut self, function: FuncId) -> ir::FuncRef {
        if let Some(callee) = self.callees.get(&function) {
            return *callee;
        }
        let declared = self.cx.object.declare_func_in_func(function, self.b.func);
        let data = self.b.func.dfg.ext_funcs[declared].clone();
        let callee = self.b.import_function(ExtFuncData { colocated: true, ..data });
        self.callees.insert(function, callee);
        callee
    }

    /// The global value of data, which is in the executable as the functions are.
    pub fn data(&mut self, data: DataId) -> ir::GlobalValue {
        if let Some(global) = self.addresses.get(&data) {
            return *global;
        }
        let global = self.cx.object.declare_data_in_func(data, self.b.func);
        if let GlobalValueData::Symbol { colocated, .. } = &mut self.b.func.global_values[global] {
            *colocated = true;
        }
        self.addresses.insert(data, global);
        global
    }

    /// The address of a constant or of data of the program object.
    pub fn address(&mut self, data: DataId) -> ir::Value {
        let global = self.data(data);
        self.b.ins().symbol_value(types::I64, global)
    }

    pub fn int(&mut self, ty: ir::Type, value: i64) -> ir::Value {
        let mask = if ty.bits() == 64 { -1 } else { (1 << ty.bits()) - 1 };
        self.b.ins().iconst(ty, value & mask)
    }

    fn inst(&mut self, inst: &Inst) -> Codegen<()> {
        let ty = self.typing.check(inst).map_err(|message| self.error(message))?;
        let place = self.cx.span(inst.span);
        self.b.set_srcloc(SourceLoc::new(place));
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
                let cond = self.one(*cond);
                let ((then, then_args), (otherwise, args)) = (self.edge(then, None), self.edge(otherwise, None));
                self.b.ins().brif(cond, then, &then_args, otherwise, &args);
            }
            Op::Switch { value, default, cases } => self.switch(*value, default, cases),
            Op::Return(value) => self.ret(*value),
            Op::Throw(error) => {
                let error = self.one(*error);
                match self.unwind.take() {
                    Some(edge) => self.jump(&edge, Some(error)),
                    None => self.throw(error)?,
                }
            }
            Op::Unreachable => {
                self.b.ins().trap(unreachable());
            }
            _ => return Err(self.error("the state machines of the `async` functions replace `suspend`")),
        }
        Ok(())
    }

    fn switch(&mut self, value: Value, default: &Edge, cases: &[(i64, Edge)]) {
        let value = self.one(value);
        let bits = self.b.func.dfg.value_type(value).bits();
        let mask = u64::MAX >> (64 - bits);
        let mut switch = Switch::new();
        let blocks: Vec<ir::Block> = cases.iter().map(|_| self.b.create_block()).collect();
        for ((case, _), block) in cases.iter().zip(&blocks) {
            switch.set_entry(u128::from(case.cast_unsigned() & mask), *block);
        }
        let otherwise = self.b.create_block();
        switch.emit(&mut self.b, value, otherwise);
        for (edge, block) in cases.iter().map(|(_, edge)| edge).chain([default]).zip(blocks.iter().chain([&otherwise]))
        {
            self.b.switch_to_block(*block);
            self.jump(edge, None);
        }
    }

    fn ret(&mut self, value: Option<Value>) {
        let parts = value.map(|v| self.parts(v)).unwrap_or_default();
        if let Some(buffer) = self.result {
            let layout = self.layout(&self.ir.ret);
            self.store_value(&layout, &parts, buffer, 0);
            self.b.ins().return_(&[]);
        } else {
            self.b.ins().return_(&parts);
        }
    }

    /// Makes the blocks with their parameters and gives the function its own.
    fn start(&mut self) {
        for block in &self.ir.blocks {
            let made = self.b.create_block();
            for param in &block.params {
                let layout = self.layout(&param.ty);
                let parts = layout.parts.iter().map(|p| self.b.append_block_param(made, clif(p.scalar))).collect();
                self.define(param.value, parts);
            }
            self.blocks.push(made);
        }
        let entry = self.b.create_block();
        self.b.append_block_params_for_function_params(entry);
        self.b.switch_to_block(entry);
        let mut given = self.b.block_params(entry).to_vec().into_iter();
        if self.cx.returns_in_memory(&self.ir.ret) {
            self.result = given.next();
        }
        for param in &self.ir.params {
            let count = self.layout(&param.ty).parts.len();
            let parts = given.by_ref().take(count).collect();
            self.define(param.value, parts);
        }
        self.b.ins().jump(self.blocks[0], &[]);
    }

    fn build(mut self) -> Codegen<Vec<Named>> {
        let place = self.cx.span(self.ir.span);
        self.b.set_srcloc(SourceLoc::new(place));
        self.start();
        for block in Cfg::new(self.ir).blocks_in_order() {
            self.b.switch_to_block(self.blocks[block]);
            for inst in &self.ir.blocks[block].insts {
                self.inst(inst)?;
            }
        }
        self.b.seal_all_blocks();
        let config = self.cx.object.target_config();
        self.b.finalize(config);
        Ok(self.named)
    }

    /// Whether `debugger` has code, which stops the program under a debugger.
    pub fn has_breakpoints(&self) -> bool {
        self.cx.options.mode != BuildMode::Release
    }
}

/// A function in Cranelift IR.
pub(crate) struct Translated {
    pub code: ir::Function,
    /// The values that hold variables, with the label of their first scalar.
    named: Vec<Named>,
}

/// The operand of each cast of `function` to an object of any type, by its result.
fn casts(function: &Function) -> HashMap<Value, Value> {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    let cast = |inst: &Inst| match &inst.op {
        Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg } => Some((inst.result?, *arg)),
        _ => None,
    };
    insts.filter_map(cast).collect()
}

/// The Cranelift IR of `function`, whose symbol is `id`.
pub(crate) fn translate<'m>(cx: &mut ModuleCx<'m>, function: &'m Function, id: FuncId) -> Codegen<Translated> {
    if function.suspends.is_some() {
        return Err(CodegenError::new(
            &*function.name,
            "it is still `async`: the lowering makes its state machine first",
        ));
    }
    let signature = cx.signature(&function.signature(), false);
    let mut out = ir::Function::with_name_signature(UserFuncName::user(0, id.as_u32()), signature);
    out.collect_debug_info();
    let mut context = FunctionBuilderContext::new();
    let typing = Typing::new(cx.ir, function);
    let builder = FunctionBuilder::new(&mut out, &mut context);
    let translation = FunctionCx {
        cx,
        b: builder,
        ir: function,
        typing,
        values: Vec::new(),
        blocks: Vec::new(),
        unwind: None,
        result: None,
        callees: HashMap::new(),
        addresses: HashMap::new(),
        buffers: HashMap::new(),
        optional_tags: HashMap::new(),
        variables: function.locals.iter().map(|local| local.value).collect(),
        casts: casts(function),
        in_frame: HashMap::new(),
        named: Vec::new(),
        labels: 0,
    };
    let named = translation.build()?;
    Ok(Translated { code: out, named })
}

/// A function in the object of its module.
pub(crate) struct Compiled<'m> {
    pub id: FuncId,
    pub function: &'m Function,
    pub lines: FunctionLines,
    pub variables: Vec<Variable>,
}

/// Compiles `function` into the object of its module.
pub(crate) fn compile<'m>(cx: &mut ModuleCx<'m>, function: &'m Function) -> Codegen<Compiled<'m>> {
    let id = cx.function(&function.name)?;
    let Translated { code, named } = translate(cx, function, id)?;
    let mut context = Context::for_function(code);
    cx.object.define_function(id, &mut context).at(&function.name)?;
    let compiled = context.compiled_code().ok_or_else(|| CodegenError::new(&*function.name, "it has no code"))?;
    let sites = call_sites(&compiled.buffer);
    if !sites.is_empty() {
        cx.exception_table(id, lsda::encode(&sites))?;
    }
    let row =
        |offset, span: Span| Row { offset, file: span.file, line: span.line, column: span.column, call: span.call };
    // The code Cranelift adds has no place of its own, and keeps the one before it.
    let placed = compiled.buffer.get_srclocs_sorted().iter().filter_map(|range| {
        let span = cx.spans.get(range.loc.as_abs().bits() as usize)?;
        Some(row(range.start, *span))
    });
    let rows = [row(0, function.span)].into_iter().chain(placed);
    let size = compiled.buffer.total_size();
    let lines = FunctionLines::new(function.name.clone(), size, function.inlined.clone(), rows);
    let variables = variables::of(cx, function, &named, compiled);
    Ok(Compiled { id, function, lines, variables })
}

/// The calls with a landing pad.
fn call_sites(buffer: &MachBufferFinalized) -> Vec<CallSite> {
    let sites = buffer.call_sites().filter_map(|site| {
        let pad = site.exception_handlers.iter().find_map(|handler| match handler {
            MachExceptionHandler::Default(offset) => Some(offset.as_offset()),
            _ => None,
        });
        pad.map(|landing_pad| CallSite { return_offset: site.ret_addr, landing_pad })
    });
    sites.collect()
}

/// A scalar of 64 bits at the start of a value.
pub(crate) const WORD_PART: Part =
    Part { offset: 0, scalar: Scalar::I64, pointer: rtc_codegen_common::layout::Pointer::No };
