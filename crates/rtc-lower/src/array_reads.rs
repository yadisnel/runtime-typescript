//! The reads and the writes of arrays and tuples shown as others (009 FR-001). Those of a type of array that others are shown as
//! become calls of a function that looks at the header, and the elements go through the functions of `array_views`. A
//! union tells its members by their headers, so the question of which one it holds changes too.

use std::collections::{BTreeMap, BTreeSet};

use rtc_ir::inst::{ConvertOp, UnaryOp};
use rtc_ir::{Declaration, Edge, Function, Inst, Module, Op, Program, Signature, Type, Value};

use crate::async_sm::types_of;
use crate::body::Body;
use crate::inline::tidy;
use crate::shown::{Conversion, Step, Text, conversions, declare_calls, ended, finish, steps};
use crate::tuple_reads::{Access as TupleAccess, Tuples};

/// What the names of the functions of a pair of arrays have after that of their module. The first gives the element at
/// an index as one of the other array.
pub(crate) const READS: &str = "#@shown.read.";
/// Stores an element of the other array at an index.
pub(crate) const WRITES: &str = "#@shown.write.";
/// Appends an element of the other array.
pub(crate) const ADDS: &str = "#@shown.add.";

/// What the program does with the elements of an array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Access {
    Read,
    Write,
    Add,
}

impl Access {
    const ALL: [Self; 3] = [Self::Read, Self::Write, Self::Add];

    /// The one of `op`, with its array.
    fn of(op: &Op) -> Option<(Self, Value)> {
        match op {
            Op::LoadElem { array, .. } => Some((Self::Read, *array)),
            Op::StoreElem { array, .. } => Some((Self::Write, *array)),
            Op::ArrayPush { array, .. } => Some((Self::Add, *array)),
            _ => None,
        }
    }

    /// The signature of a function that does it on an array of `element`.
    fn signature(self, element: &Type) -> Signature {
        let (array, element) = (Type::array(element.clone()), element.clone());
        match self {
            Self::Read => Signature { params: vec![array, Type::I64], ret: element },
            Self::Write => Signature { params: vec![array, Type::I64, element], ret: Type::Void },
            Self::Add => Signature { params: vec![array, element], ret: Type::Void },
        }
    }

    /// The function of the pair of `conversion` that does it.
    fn function(self, conversion: &Conversion) -> String {
        match self {
            Self::Read => conversion.function.clone(),
            Self::Write => conversion.function.replace(READS, WRITES),
            Self::Add => conversion.function.replace(READS, ADDS),
        }
    }

    /// The instruction that does it on an array that is what it is shown as.
    fn direct(self, args: &[Value], barrier: bool) -> Op {
        match (self, args) {
            (Self::Write, [array, index, value]) => {
                Op::StoreElem { array: *array, index: *index, value: *value, barrier }
            }
            (Self::Add, [array, value]) => Op::ArrayPush { array: *array, value: *value, barrier },
            (_, args) => Op::LoadElem { array: args[0], index: args[1] },
        }
    }
}

/// The functions that do what the program does with the elements of a type of array.
type Names = BTreeMap<(Text, Access), String>;

/// Changes the accesses of `program`.
pub(crate) fn change(program: &mut Program) {
    let (tuples, positions) = Tuples::new(program);
    let conversions = conversions(program, READS);
    let made: BTreeSet<Text> = program.modules.iter().flat_map(made_in).collect();
    let steps = conversions.keys().map(|shown| (shown.clone(), steps(shown, &conversions, &made)));
    let steps: BTreeMap<Text, Vec<Step<'_>>> = steps.filter(|(_, steps)| !steps.is_empty()).collect();
    let mut added = Vec::new();
    let mut names = Names::new();
    for (shown, steps) in &steps {
        for access in Access::ALL {
            // From the last step, which has an array that is what it is shown as.
            let mut next = None;
            for step in steps.iter().rev() {
                let at = step.conversion.module;
                let name = format!("{}#@element.{}", program.modules[at].name, added.len());
                added.push((at, accessor(&program.modules[at], name.clone(), access, step, next.take())));
                next = Some(name);
            }
            names.extend(next.map(|name| ((shown.clone(), access), name)));
        }
    }
    for module in &mut program.modules {
        change_module(module, (&names, &tuples), &|element| arrays_of(element, &steps, &made));
    }
    for (module, function) in added.into_iter().chain(positions) {
        let module = &mut program.modules[module];
        declare_calls(module, &function);
        module.functions.push(function);
    }
}

/// The types of the elements of the arrays that a module makes, or that the runtime makes for it.
fn made_in(module: &Module) -> Vec<Text> {
    let insts = module.functions.iter().flat_map(|function| &function.blocks).flat_map(|block| &block.insts);
    let made = insts.filter_map(|inst| match &inst.op {
        Op::Alloc { ty: Type::Array(element), .. } => Some(module.identity(element)),
        Op::Convert { ty: ty @ Type::Array(element), .. } if module.is_made_by_runtime(ty) => {
            Some(module.identity(element))
        }
        _ => None,
    });
    made.collect()
}

/// The types of the elements of the arrays that an array of `element` may be.
fn arrays_of(element: &str, steps: &BTreeMap<Text, Vec<Step<'_>>>, made: &BTreeSet<Text>) -> Vec<Text> {
    let own = made.get(element).into_iter();
    own.chain(steps.get(element).into_iter().flatten().flat_map(|step| &step.made)).cloned().collect()
}

/// The function `name` that does `access` on an array when it is one of `step`, and leaves the others to `next`.
fn accessor(module: &Module, name: String, access: Access, step: &Step<'_>, next: Option<String>) -> Function {
    let shown = &step.conversion.signature.ret;
    let Signature { params, ret } = access.signature(shown);
    let mut body = Body::new(rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let mut args: Vec<Value> = params.into_iter().map(|ty| body.param(ty)).collect();
    let object = body.emit(Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: args[0] }, Type::Ptr);
    let converted = body.block();
    for made in &step.made {
        let is_made = body.emit(Op::ArrayOf { object, element: made.clone() }, Type::I1);
        let other = body.block();
        body.branch(is_made, converted, other);
        body.go_to(other);
    }
    let op = match next {
        Some(function) => Op::Call { function, args: args.clone() },
        None => access.direct(&args, module.is_collected(shown)),
    };
    finish(&mut body, op, &ret);
    body.go_to(converted);
    let made = step.conversion.signature.params[0].clone();
    args[0] = body.emit(Op::Convert { op: ConvertOp::Cast, ty: made.clone(), arg: args[0] }, made);
    finish(&mut body, Op::Call { function: access.function(step.conversion), args }, &ret);
    ended(body, name, ret)
}

/// What the header of a list tells.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Made {
    /// An array of the elements that the text names.
    Array(Text),
    /// A tuple of the shape.
    Tuple(u32),
}

impl Made {
    /// What asks whether `object` is one.
    fn asked(&self, object: Value) -> Op {
        match self {
            Self::Array(element) => Op::ArrayOf { object, element: element.clone() },
            Self::Tuple(shape) => Op::InstanceOf { value: object, shape: *shape },
        }
    }
}

/// The function `name` that says whether an object, given as a `ty`, is one of `lists`.
fn question(name: String, ty: Type, lists: &[Made]) -> Function {
    let mut body = Body::new(rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let object = body.param(ty);
    let found = body.block();
    for list in lists {
        let is_one = body.emit(list.asked(object), Type::I1);
        let other = body.block();
        body.branch(is_one, found, other);
        body.go_to(other);
    }
    finish(&mut body, Op::Iconst { ty: Type::I1, value: 0 }, &Type::I1);
    body.go_to(found);
    finish(&mut body, Op::Iconst { ty: Type::I1, value: 1 }, &Type::I1);
    ended(body, name, Type::I1)
}

/// The lists that the members of `union` may be besides what they say, each with the index of its member.
fn hidden(module: &Module, union: u32, tuples: &Tuples, arrays: &dyn Fn(&str) -> Vec<Text>) -> Vec<(Made, i64)> {
    let said = module.unions[union as usize].iter().map(|member| match member {
        Type::Array(element) => Some(Made::Array(module.identity(element))),
        Type::Struct(shape) => Some(Made::Tuple(*shape)),
        _ => None,
    });
    let said: Vec<Option<Made>> = said.collect();
    let shown = (0..).zip(&said).filter_map(|(at, list)| Some((at, list.as_ref()?)));
    let all = shown.flat_map(|(at, list)| {
        let made: Vec<Made> = match list {
            Made::Array(element) => arrays(element).into_iter().map(Made::Array).collect(),
            Made::Tuple(shape) => tuples.others(module, *shape).into_iter().flatten().map(Made::Tuple).collect(),
        };
        made.into_iter().map(move |made| (made, at))
    });
    all.filter(|(made, _)| !said.contains(&Some(made.clone()))).collect()
}

/// The function `name` that gives the index of the member that a value of `union` holds, one of which may be one of the
/// lists `hidden`.
fn member(module: &Module, name: String, union: u32, hidden: &[(Made, i64)]) -> Function {
    let mut body = Body::new(rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let value = body.param(Type::Union(union));
    let tag = body.emit(Op::Unary { op: UnaryOp::UnionTag, arg: value }, Type::I32);
    let (ask, known) = (body.block(), body.block());
    let object = body.block_param(ask, Type::Ptr);
    let mut cases = Vec::new();
    // A header that is of no member gives any of those held as a pointer.
    for (at, ty) in (0..).zip(&module.unions[union as usize]).filter(|(_, ty)| ty.is_object() || **ty == Type::Str) {
        let block = body.block();
        cases.push((i64::from(at), Edge { block, args: Vec::new() }));
        let entry = body.at();
        body.go_to(block);
        let mut held = body.emit(Op::UnionPayload { value, member: at }, ty.clone());
        if *ty != Type::Ptr {
            held = body.emit(Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: held }, Type::Ptr);
        }
        body.jump_with(ask, held);
        body.go_to(entry);
    }
    body.end(Op::Switch { value: tag, default: Edge { block: known, args: Vec::new() }, cases });
    body.go_to(ask);
    for (made, at) in hidden {
        let is_made = body.emit(made.asked(object), Type::I1);
        let (found, other) = (body.block(), body.block());
        body.branch(is_made, found, other);
        body.go_to(found);
        finish(&mut body, Op::Iconst { ty: Type::I32, value: *at }, &Type::I32);
        body.go_to(other);
    }
    body.jump(known);
    body.go_to(known);
    body.end(Op::Return(Some(tag)));
    ended(body, name, Type::I32)
}

/// What a module gets.
struct Changes<'c> {
    module: &'c Module,
    names: &'c Names,
    tuples: &'c Tuples,
    /// The arrays that one of an element may be.
    arrays: &'c dyn Fn(&str) -> Vec<Text>,
    /// The functions called, with their signatures.
    called: BTreeMap<String, Signature>,
    /// The functions that ask whether an object is one of several lists, by the type asked for.
    questions: BTreeMap<Text, Function>,
    /// The functions that tell the member of a union, for those that need one.
    tags: BTreeMap<u32, Option<Function>>,
}

impl Changes<'_> {
    /// Changes `inst`, whose values have the `types`; `own` are the arrays its function makes. Gives whether it lost its
    /// unwind edge: an access of an array that is what it says never throws.
    fn inst(&mut self, inst: &mut Inst, types: &[Type], own: &BTreeSet<Value>) -> bool {
        match &inst.op {
            Op::ArrayOf { object, element } => {
                let lists: Vec<Made> = (self.arrays)(element).into_iter().map(Made::Array).collect();
                inst.op = self.question((*object, &types[object.0 as usize]), element, &lists);
            }
            Op::InstanceOf { value, shape } => {
                if let Some(lists) = self.tuples.others(self.module, *shape) {
                    let lists: Vec<Made> = lists.into_iter().map(Made::Tuple).collect();
                    let name = &self.module.shapes[*shape as usize].name;
                    inst.op = self.question((*value, &types[value.0 as usize]), name, &lists);
                }
            }
            Op::LoadField { .. } | Op::StoreField { .. } => return self.position(inst, types, own),
            Op::Unary { op: UnaryOp::UnionTag, arg } => {
                if let Type::Union(union) = types[arg.0 as usize]
                    && let Some(function) = self.tag(union)
                {
                    inst.op = Op::Call { function, args: vec![*arg] };
                }
            }
            op => {
                let Some((access, array)) = Access::of(op) else { return false };
                let Type::Array(element) = &types[array.0 as usize] else { return false };
                let name = self.names.get(&(self.module.identity(element), access)).filter(|_| !own.contains(&array));
                let Some(name) = name else { return inst.unwind.take().is_some() };
                self.called.insert(name.clone(), access.signature(element));
                inst.op = Op::Call { function: name.clone(), args: op.operands() };
            }
        }
        false
    }

    /// The same for an access of a field.
    fn position(&mut self, inst: &mut Inst, types: &[Type], own: &BTreeSet<Value>) -> bool {
        let Some((access, tuple, field)) = TupleAccess::of(&inst.op) else { return false };
        let ty = &types[tuple.0 as usize];
        let Type::Struct(shape) = ty else { return false };
        let name = self.tuples.function(self.module, *shape, (field, access)).filter(|_| !own.contains(&tuple));
        let Some(name) = name else { return inst.unwind.take().is_some() };
        let element = &self.module.shapes[*shape as usize].fields[field as usize].ty;
        self.called.insert(name.clone(), access.signature(ty, element));
        inst.op = Op::Call { function: name.clone(), args: inst.op.operands() };
        false
    }

    /// What tells whether `object`, of type `ty`, is one of `lists`: those that one of the type `asked` may be.
    fn question(&mut self, (object, ty): (Value, &Type), asked: &str, lists: &[Made]) -> Op {
        match lists {
            [] => Op::Iconst { ty: Type::I1, value: 0 },
            [only] => only.asked(object),
            several => {
                let name = format!("{}#@is_list.{}", self.module.name, self.questions.len());
                let key = format!("{asked} in {}", self.module.identity(ty));
                let asked = self.questions.entry(key).or_insert_with(|| question(name, ty.clone(), several));
                Op::Call { function: asked.name.clone(), args: vec![object] }
            }
        }
    }

    /// The function that tells the member of `union`; none when the headers do.
    fn tag(&mut self, union: u32) -> Option<String> {
        let made = self.tags.entry(union).or_insert_with(|| {
            let hidden = hidden(self.module, union, self.tuples, self.arrays);
            let name = format!("{}#@member.{union}", self.module.name);
            (!hidden.is_empty()).then(|| member(self.module, name, union, &hidden))
        });
        made.as_ref().map(|function| function.name.clone())
    }
}

/// Makes the accesses of `module` calls of the functions `names`. `arrays` gives what an array of an element may be.
fn change_module(module: &mut Module, (names, tuples): (&Names, &Tuples), arrays: &dyn Fn(&str) -> Vec<Text>) {
    let mut functions = std::mem::take(&mut module.functions);
    let (called, questions, tags) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let mut changes = Changes { module, names, tuples, arrays, called, questions, tags };
    for function in &mut functions {
        let is_of_lists = |op: &Op| {
            matches!(op, Op::ArrayOf { .. } | Op::InstanceOf { .. } | Op::Unary { op: UnaryOp::UnionTag, .. })
                || Access::of(op).is_some()
                || TupleAccess::of(op).is_some()
        };
        if !function.blocks.iter().flat_map(|block| &block.insts).any(|inst| is_of_lists(&inst.op)) {
            continue;
        }
        let types = types_of(module, function);
        let own = made_here(function);
        let mut has_other_edges = false;
        for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
            has_other_edges |= changes.inst(inst, &types, &own);
        }
        if has_other_edges {
            // Nothing else may lead to the block that took the error.
            tidy(function);
        }
    }
    let Changes { called, questions, tags, .. } = changes;
    functions.extend(questions.into_values().chain(tags.into_values().flatten()));
    module.functions = functions;
    let own = format!("{}#", module.name);
    let others = called.into_iter().filter(|(name, _)| !name.starts_with(&own));
    module.declarations.extend(others.map(|(name, signature)| Declaration { name, signature }));
}

/// The arrays that `function` makes, which are what they say.
fn made_here(function: &Function) -> BTreeSet<Value> {
    let is_made = |inst: &&Inst| matches!(inst.op, Op::Alloc { .. });
    function.blocks.iter().flat_map(|block| &block.insts).filter(is_made).filter_map(|inst| inst.result).collect()
}
