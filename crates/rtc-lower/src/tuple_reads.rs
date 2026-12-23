//! The reads and the writes of tuples shown as others (009 FR-001). Those of a type of tuple that others are shown as
//! become calls of a function that looks at the header, and the elements go through the functions of `tuple_views`. The
//! accesses of any other tuple stay as they are.

use std::collections::{BTreeMap, BTreeSet};

use rtc_ir::inst::ConvertOp;
use rtc_ir::{Function, Module, Op, Program, Signature, Type, Value};

use crate::body::Body;
use crate::shown::{Step, Text, conversions, ended, finish, steps};
use crate::ssa::index;
use crate::text::TUPLE;

/// What the name of the function that shows a tuple as another has after that of its module.
pub(crate) const SHOWS: &str = "#@tuple.as.";
const READS: &str = "#@tuple.read.";
const WRITES: &str = "#@tuple.write.";

/// The function that reads the element at `at` of a tuple that `shows` shows as another.
pub(crate) fn read_of(shows: &str, at: usize) -> String {
    format!("{}.{at}", shows.replace(SHOWS, READS))
}

/// The function that writes it.
pub(crate) fn write_of(shows: &str, at: usize) -> String {
    format!("{}.{at}", shows.replace(SHOWS, WRITES))
}

/// What the program does with an element of a tuple.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Access {
    Read,
    Write,
}

impl Access {
    /// The one of `op`, with its object and its field.
    pub fn of(op: &Op) -> Option<(Self, Value, u32)> {
        match op {
            Op::LoadField { object, field } => Some((Self::Read, *object, *field)),
            Op::StoreField { object, field, .. } => Some((Self::Write, *object, *field)),
            _ => None,
        }
    }

    /// The signature of a function that does it on the element of type `element` of a `tuple`.
    pub fn signature(self, tuple: &Type, element: &Type) -> Signature {
        let (tuple, element) = (tuple.clone(), element.clone());
        match self {
            Self::Read => Signature { params: vec![tuple], ret: element },
            Self::Write => Signature { params: vec![tuple, element], ret: Type::Void },
        }
    }
}

/// The tuples of the program that are shown as others.
#[derive(Default)]
pub(crate) struct Tuples {
    /// The functions that do what the program does with the elements of a type of tuple that others are shown as.
    names: BTreeMap<(Text, u32, Access), String>,
    /// The tuples that one of a type may be, for those types.
    others: BTreeMap<Text, BTreeSet<Text>>,
}

impl Tuples {
    /// The tuples of `program`, and the functions to add, each with the index of its module. The modules get the shapes
    /// of the tuples that they ask for.
    pub fn new(program: &mut Program) -> (Self, Vec<(usize, Function)>) {
        let conversions = conversions(program, SHOWS);
        let made = made_in(program);
        let all: BTreeSet<Text> = made.keys().cloned().collect();
        let steps = conversions.keys().map(|shown| (shown.clone(), steps(shown, &conversions, &all)));
        let steps: BTreeMap<Text, Vec<Step<'_>>> = steps.filter(|(_, steps)| !steps.is_empty()).collect();
        let mut tuples = Self::default();
        for (shown, steps) in &steps {
            let own = all.get(shown).into_iter();
            let others = own.chain(steps.iter().flat_map(|step| &step.made)).cloned().collect();
            tuples.others.insert(shown.clone(), others);
        }
        tuples.share_shapes(program, &made);
        let mut added = Vec::new();
        for (shown, steps) in &steps {
            let size =
                conversions[shown].values().next().map_or(0, |c| size_of(&program.modules[c.module], &c.signature.ret));
            for (at, access) in (0..size).flat_map(|at| [(at, Access::Read), (at, Access::Write)]) {
                // From the last step, which has a tuple that is what it is shown as.
                let mut next = None;
                for step in steps.iter().rev() {
                    let module = step.conversion.module;
                    let name = format!("{}#@position.{}", program.modules[module].name, added.len());
                    added.push((
                        module,
                        accessor(&program.modules[module], name.clone(), (at, access), step, next.take()),
                    ));
                    next = Some(name);
                }
                tuples.names.extend(next.map(|name| ((shown.clone(), index(at), access), name)));
            }
        }
        (tuples, added)
    }

    /// Gives each module the shapes of the tuples that one of its types may be.
    fn share_shapes(&self, program: &mut Program, made: &BTreeMap<Text, (usize, u32)>) {
        for to in 0..program.modules.len() {
            let shapes = program.modules[to].shapes.iter().filter_map(|shape| self.others.get(&shape.name));
            let wanted: BTreeSet<&Text> = shapes.flatten().collect();
            for (from, shape) in wanted.into_iter().filter_map(|name| made.get(name)).filter(|(from, _)| *from != to) {
                let mut module = std::mem::take(&mut program.modules[to]);
                crate::inline::share_shape(&program.modules[*from], &mut module, *shape);
                program.modules[to] = module;
            }
        }
    }

    /// The shapes in `module` of the tuples that one of the shape `shape` may be; none when it is only one of its own.
    pub fn others(&self, module: &Module, shape: u32) -> Option<Vec<u32>> {
        let others = self.others.get(&module.shapes[shape as usize].name)?;
        Some(others.iter().filter_map(|name| shape_named(module, name)).collect())
    }

    /// The function that does `access` on the element `field` of a tuple of the shape `shape` of `module`.
    pub fn function(&self, module: &Module, shape: u32, (field, access): (u32, Access)) -> Option<&String> {
        self.names.get(&(module.shapes[shape as usize].name.clone(), field, access))
    }
}

fn shape_named(module: &Module, name: &str) -> Option<u32> {
    module.shapes.iter().position(|shape| shape.name == name).map(index)
}

fn size_of(module: &Module, tuple: &Type) -> usize {
    if let Type::Struct(shape) = tuple { module.shapes[*shape as usize].fields.len() } else { 0 }
}

/// The types of the tuples that the program makes, each with a module that has it and its shape there.
fn made_in(program: &Program) -> BTreeMap<Text, (usize, u32)> {
    let mut made = BTreeMap::new();
    for (at, module) in program.modules.iter().enumerate() {
        for inst in module.functions.iter().flat_map(|function| &function.blocks).flat_map(|block| &block.insts) {
            if let Op::Alloc { ty: Type::Struct(shape), .. } = &inst.op
                && module.shapes[*shape as usize].name.starts_with(TUPLE)
            {
                made.entry(module.shapes[*shape as usize].name.clone()).or_insert((at, *shape));
            }
        }
    }
    made
}

/// The function `name` that does `access` on the element at `at` of a tuple when it is one of `step`, and leaves the
/// others to `next`.
fn accessor(
    module: &Module,
    name: String,
    (at, access): (usize, Access),
    step: &Step<'_>,
    next: Option<String>,
) -> Function {
    let shown = &step.conversion.signature.ret;
    let field = index(at);
    let element = module.type_at(shown, &[field]).cloned().unwrap_or(Type::Undefined);
    let Signature { params, ret } = access.signature(shown, &element);
    let mut body = Body::new(rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let mut args: Vec<Value> = params.into_iter().map(|ty| body.param(ty)).collect();
    let object = body.emit(Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: args[0] }, Type::Ptr);
    let converted = body.block();
    for shape in step.made.iter().filter_map(|made| shape_named(module, made)) {
        let is_made = body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
        let other = body.block();
        body.branch(is_made, converted, other);
        body.go_to(other);
    }
    let op = match (next, args.as_slice()) {
        (Some(function), _) => Op::Call { function, args: args.clone() },
        (None, [tuple, value]) => {
            Op::StoreField { object: *tuple, field, value: *value, barrier: module.is_collected(&element) }
        }
        (None, _) => Op::LoadField { object: args[0], field },
    };
    finish(&mut body, op, &ret);
    body.go_to(converted);
    let made = step.conversion.signature.params[0].clone();
    args[0] = body.emit(Op::Convert { op: ConvertOp::Cast, ty: made.clone(), arg: args[0] }, made);
    let function = match access {
        Access::Read => read_of(&step.conversion.function, at),
        Access::Write => write_of(&step.conversion.function, at),
    };
    finish(&mut body, Op::Call { function, args }, &ret);
    ended(body, name, ret)
}
