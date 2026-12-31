//! Where each allocation goes: the frame, the arena or the heap, as the escape analysis says. The
//! analysis reads the source, so it does not see the objects the lowering adds. One of them that holds a value goes
//! where the value is, and a value that one of them may hold leaves the frame.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::escape::{Allocation, Region as Decision};
use rtc_analysis::model::{FunctionId, Node};
use rtc_ir::inst::Region;
use rtc_ir::{Function, Module, Op, Program, Signature, Type, Value};
use rtc_swc::common::Span;
use rtc_types::ir::SymbolId;

use crate::captures::declared;
use crate::context::{FunctionCx, Lower, ModuleCx};

/// The region argument of the runtime functions that allocate in the heap, and in the arena when there is one.
pub(crate) const REGION_HEAP: i64 = 0;
pub(crate) const REGION_ARENA: i64 = 1;

/// What the objects the lowering adds hold, in the whole program.
#[derive(Debug, Default)]
pub(crate) struct Held {
    /// The signatures of the closures, as [`erased`] writes them.
    closures: BTreeSet<String>,
    /// Whether one of them holds an object of a shape.
    objects: bool,
}

impl Held {
    /// Adds what another module holds.
    pub fn join(&mut self, next: Self) {
        self.closures.extend(next.closures);
        self.objects |= next.objects;
    }
}

impl ModuleCx<'_> {
    /// Where the `kind` that the source at `span` makes goes.
    pub fn region_of(&self, kind: AllocationKind, span: Span) -> Lower<Decision> {
        let node = Node::new(self.file, span);
        let escape = &self.shared.analysis.escape;
        if kind == AllocationKind::Closure && escape.constant.contains(&node) {
            return Ok(Decision::Heap);
        }
        let found = self.allocations().get(&(node, kind));
        found.map_or_else(|| self.fail(span, "an allocation the analysis did not find"), |found| Ok(found.region))
    }

    /// The allocations of the version of the function being lowered.
    pub fn allocations(&self) -> &BTreeMap<(Node, AllocationKind), Allocation> {
        let escape = &self.shared.analysis.escape;
        if self.for_requests { &escape.for_requests.allocations } else { &escape.allocations }
    }

    /// Whether the call at `call` of the function `id` by its name runs its version for requests.
    pub fn is_for_requests(&self, id: FunctionId, call: Span) -> bool {
        let versions = &self.shared.analysis.escape.for_requests;
        versions.functions.contains(&id) && versions.calls.contains(&(self.for_requests, Node::new(self.file, call)))
    }

    /// Where the cell of the captured variable `symbol` goes.
    pub fn region_of_cell(&self, symbol: SymbolId, span: Span) -> Lower<Decision> {
        let found = self.shared.analysis.escape.captured.get(&declared(self.program(), symbol));
        found.map_or_else(|| self.fail(span, "a variable the analysis did not find"), |region| Ok(*region))
    }

    /// Notes that an object the lowering adds holds a value of type `ty`.
    pub fn hold(&self, ty: &Type) {
        let mut held = self.shared.held.borrow_mut();
        match ty {
            Type::Closure(_) => {
                held.closures.insert(erased(ty));
            }
            Type::Struct(_) | Type::Ptr | Type::Union(_) => held.objects = true,
            _ => {}
        }
    }
}

impl FunctionCx<'_, '_> {
    /// A new object of `ty`, a shape.
    pub fn alloc(&mut self, ty: Type, decision: Decision) -> Value {
        self.allocate(ty, None, decision)
    }

    /// A new object of `ty`, a shape or an array, that the lowering adds to hold `value` or what `value` holds. An array
    /// is empty.
    pub fn alloc_beside(&mut self, ty: Type, value: Value) -> Value {
        self.cx.hold(self.body.type_of(value));
        self.body.emit(Op::Alloc { region: Region::Beside, ty: ty.clone(), capacity: Some(value) }, ty)
    }

    /// An empty array of `element` with room for `capacity`.
    pub fn new_array(&mut self, element: &Type, capacity: Value, decision: Decision) -> Value {
        self.allocate(Type::array(element.clone()), Some(capacity), decision)
    }

    fn allocate(&mut self, ty: Type, capacity: Option<Value>, decision: Decision) -> Value {
        let region = match decision {
            Decision::Stack => Region::Stack,
            // `alloc_arena` takes the heap when there is no arena.
            Decision::Arena | Decision::Both => Region::Arena,
            Decision::Heap => Region::Heap,
        };
        let value = self.body.emit(Op::Alloc { region, ty: ty.clone(), capacity }, ty);
        if matches!(decision, Decision::Stack | Decision::Arena) {
            self.local.insert(value);
        }
        value
    }

    /// The region argument for a runtime function that makes the string of the expression at `span`.
    pub fn string_region(&self, span: Span) -> Lower<i64> {
        self.cx.region_of(AllocationKind::String, span).map(argument)
    }

    /// The same for the call at `span` of a function of the runtime, which gives a string or an object.
    pub fn made_region(&self, span: Span) -> Lower<i64> {
        self.string_region(span).or_else(|_| self.cx.region_of(AllocationKind::Native, span).map(argument))
    }
}

/// What a function of the runtime takes for `decision`: it takes the heap when there is no arena.
fn argument(decision: Decision) -> i64 {
    if decision == Decision::Heap { REGION_HEAP } else { REGION_ARENA }
}

/// A type as its text, the same for two types that could be of one value: the modules number their shapes and unions
/// apart, and an object is also seen as a `ptr`.
fn erased(ty: &Type) -> String {
    match ty {
        Type::Closure(signature) => {
            let params: Vec<String> = signature.params.iter().map(erased).collect();
            format!("({}) -> {}", params.join(", "), erased(&signature.ret))
        }
        Type::Union(_) => "union".to_owned(),
        ty if ty.is_object() => "object".to_owned(),
        ty => ty.to_string(),
    }
}

/// Moves to the arena the objects of the frame that an object the lowering added may hold.
pub(crate) fn settle(program: &mut Program, held: &Held) {
    for module in &mut program.modules {
        let closures: HashMap<&str, String> =
            module.functions.iter().map(|f| (&*f.name, erased(&closure_type(f)))).collect();
        let is_held = |function: &str| closures.get(function).is_some_and(|ty| held.closures.contains(ty));
        let changes: Vec<Vec<Place>> = module.functions.iter().map(|f| changes(module, f, held, is_held)).collect();
        for (function, places) in module.functions.iter_mut().zip(changes) {
            for (block, inst) in places {
                match &mut function.blocks[block].insts[inst].op {
                    Op::Alloc { region, .. } => *region = Region::Arena,
                    // The heap takes the object when there is no arena.
                    Op::StoreField { barrier, .. } => *barrier = true,
                    _ => {}
                }
            }
        }
    }
}

/// An instruction, by the position of its block and its own.
type Place = (usize, usize);

/// The allocations of `function` that leave the frame, and the stores into them that need a barrier then.
fn changes(module: &Module, function: &Function, held: &Held, is_held: impl Fn(&str) -> bool) -> Vec<Place> {
    let mut out = Vec::new();
    for (shape, object) in leaving(function, held, is_held) {
        let fields = &module.shapes[shape as usize].fields;
        for (block, body) in function.blocks.iter().enumerate() {
            for (position, inst) in body.insts.iter().enumerate() {
                let changes = match &inst.op {
                    Op::Alloc { region: Region::Stack, .. } => inst.result.is_some_and(|made| object.contains(&made)),
                    Op::StoreField { object: target, field, .. } => {
                        // A value of a union may be another object, whose shape has more fields.
                        let field = fields.get(*field as usize);
                        object.contains(target) && field.is_some_and(|field| module.is_collected(&field.ty))
                    }
                    _ => false,
                };
                if changes {
                    out.push((block, position));
                }
            }
        }
    }
    out
}

/// The type of the closures of `function`, which takes its environment first.
fn closure_type(function: &Function) -> Type {
    let params = function.params.iter().skip(1).map(|p| p.ty.clone()).collect();
    Type::Closure(Box::new(Signature::new(params, function.ret.clone())))
}

/// The objects of the frame of `function` that must leave it, each with its shape and the values that point to it.
fn leaving(function: &Function, held: &Held, is_held: impl Fn(&str) -> bool) -> Vec<(u32, HashSet<Value>)> {
    let insts = || function.blocks.iter().flat_map(|b| &b.insts);
    let made = insts().filter_map(|inst| match &inst.op {
        Op::Alloc { region: Region::Stack, ty: Type::Struct(shape), .. } => Some((*shape, inst.result?)),
        _ => None,
    });
    let leaves = |object: &HashSet<Value>| {
        held.objects
            || insts().any(|inst| {
                let Op::MakeClosure { function, env: Some(env) } = &inst.op else { return false };
                object.contains(env) && is_held(function)
            })
    };
    let objects = made.map(|(shape, object)| (shape, aliases(function, object)));
    objects.filter(|(_, object)| leaves(object)).collect()
}

/// The values of `function` that may point to `object`, or that are a closure whose environment does.
pub(crate) fn aliases(function: &Function, object: Value) -> HashSet<Value> {
    let mut out = HashSet::from([object]);
    loop {
        let before = out.len();
        for inst in function.blocks.iter().flat_map(|b| &b.insts) {
            let from = match &inst.op {
                Op::Convert { arg: value, .. }
                | Op::MakeUnion { value, .. }
                | Op::UnionPayload { value, .. }
                | Op::CheckedCast { value, .. }
                | Op::MakeClosure { env: Some(value), .. } => vec![*value],
                Op::BindClosure { closure, object } => vec![*closure, *object],
                _ => Vec::new(),
            };
            out.extend(inst.result.filter(|_| from.iter().any(|value| out.contains(value))));
            for edge in inst.all_edges() {
                let params = &function.blocks[edge.block.0 as usize].params;
                let given = params.iter().rev().zip(edge.args.iter().rev());
                let reached: Vec<Value> = given.filter(|(_, arg)| out.contains(arg)).map(|(p, _)| p.value).collect();
                out.extend(reached);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}
