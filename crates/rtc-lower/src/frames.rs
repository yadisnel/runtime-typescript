//! The objects that nothing keeps, in the frame. The escape analysis decides where an object goes from the source, before
//! the calls are inlined and without the objects that the lowering adds. This pass reads the code that is left.
//!
//! An object of a few fields goes in the frame of its function when nothing has it after the function ends. When a
//! function returns an object that it makes, and a caller that calls it by its name does not keep it, the caller gives it
//! a place of its own frame: the function has a second version, with that place as its first parameter, for those
//! callers. A place holds one object at a time, so nothing may read the object before when another one takes it.
//!
//! It runs after `inline.rs` and before the functions that wait are split. Those are left as they are: their values
//! live in their state.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_analysis::parallel::{Here, Workers, in_parallel};
use rtc_ir::inst::Region;
use rtc_ir::{Declaration, Function, Inst, Module, Op, Param, Program, Type, Value, import};
use rtc_types::fast_hash::Set;

mod life;
mod names;

use crate::inline::{tidy, values_of};
use life::Life;
pub(crate) use names::may_be_object;
use names::{Object, Place, Reads, Uses, called, insts};

/// What the name of the version of a function that makes its result in a place of its caller ends in.
const PLACED: &str = ".@placed";
/// The most instructions of a function that has that version: the code of a longer one, twice in the program, costs more
/// than the memory of its result.
const MAX_PLACED_SIZE: usize = 5_000;
/// The most fields of an object that goes in a frame.
const MAX_FIELDS: usize = 8;

/// An object that a function makes, or that a function it calls does.
#[derive(Debug)]
struct Made {
    at: Place,
    names: Set<Value>,
    /// What the function still reads when it makes the object.
    before: BTreeSet<Value>,
}

impl Made {
    /// Whether this object and `other` can use one place: none is read once the other is made.
    fn takes_turns_with(&self, other: &Made) -> bool {
        self.before.iter().all(|value| !other.names.contains(value))
            && other.before.iter().all(|value| !self.names.contains(value))
    }
}

/// The objects of a function that nothing keeps.
#[derive(Debug, Default)]
struct Found {
    /// Those it makes for itself.
    own: Vec<Place>,
    /// The calls whose result it does not give to its caller.
    calls: Vec<Place>,
    /// Those that it may return, the ones it makes before the results of its calls.
    returned: Vec<Made>,
}

/// Moves to the frames of `program` the objects that nothing keeps.
pub fn run(program: &mut Program) {
    run_with(program, &Here);
}

/// The same with `workers`, which read the functions.
pub fn run_with(program: &mut Program, workers: &dyn Workers) {
    let uses = Uses::new(program, workers);
    let functions = program.modules.iter().enumerate().flat_map(|(module, data)| {
        data.functions.iter().enumerate().map(move |(at, function)| (function.name.clone(), (module, at)))
    });
    let places: BTreeMap<String, (usize, usize)> = functions.collect();
    let returns_object = |name: &str| {
        let place = places.get(name);
        place.is_some_and(|(module, at)| may_be_object(&program.modules[*module].functions[*at].ret))
    };
    let all: Vec<&(usize, usize)> = places.values().collect();
    let found = in_parallel(workers, all.len(), |place| {
        let (module, at) = *all[place];
        let data = &program.modules[module];
        found_in(data, &data.functions[at], &uses, &returns_object)
    });
    let found: HashMap<String, Found> = places.keys().cloned().zip(found).collect();
    let mut pass = Pass { program, places, found, placed: BTreeMap::new() };
    pass.find_placed();
    pass.rewrite();
}

/// The objects of `function`, of `module`, that nothing keeps.
fn found_in(module: &Module, function: &Function, uses: &Uses, returns_object: &dyn Fn(&str) -> bool) -> Found {
    let mut found = Found::default();
    let is_made = |inst: &Inst| match &inst.op {
        Op::Alloc { region: Region::Arena | Region::Heap, ty: Type::Struct(shape), .. } => {
            module.shapes[*shape as usize].fields.len() <= MAX_FIELDS
        }
        _ => false,
    };
    let is_asked = |inst: &Inst| is_made(inst) || called(inst).is_some_and(returns_object);
    if function.suspends.is_some() || !insts(function).any(is_asked) {
        return found;
    }
    let (reads, life) = (Reads::new(function), Life::new(function));
    let has_version = insts(function).nth(MAX_PLACED_SIZE).is_none();
    let mut results = Vec::new();
    for (block, _) in function.blocks.iter().enumerate().rev().filter(|(_, data)| data.insts.iter().any(is_asked)) {
        life.backwards(function, block, |at, inst, before| {
            let Some(result) = inst.result.filter(|_| is_asked(inst)) else { return };
            let Object { names, kept, returned } = reads.object(function, result, uses);
            if kept || (returned && !has_version) || names.iter().any(|value| before.contains(value)) {
                return;
            }
            match (returned, is_made(inst)) {
                (false, true) => found.own.push(at),
                (false, false) => found.calls.push(at),
                (true, true) => found.returned.push(Made { at, names, before: before.clone() }),
                (true, false) => results.push(Made { at, names, before: before.clone() }),
            }
        });
    }
    // The places were seen from the last one, and the passes that read them go from the first one.
    found.own.reverse();
    found.calls.reverse();
    found.returned.reverse();
    found.returned.extend(results.into_iter().rev());
    found
}

/// What the second version of a function puts in the place that its caller gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Placed {
    /// Where it makes each object.
    at: Vec<Place>,
    /// The shapes of the objects: the module of each one and its number there.
    shapes: BTreeSet<(usize, u32)>,
}

struct Pass<'p> {
    program: &'p mut Program,
    /// The module of each function and its position there.
    places: BTreeMap<String, (usize, usize)>,
    found: HashMap<String, Found>,
    /// The functions that have a second version when something asks for it.
    placed: BTreeMap<String, Placed>,
}

impl Pass<'_> {
    fn function(&self, name: &str) -> &Function {
        let (module, at) = self.places[name];
        &self.program.modules[module].functions[at]
    }

    fn inst(&self, name: &str, (block, position): Place) -> &Inst {
        &self.function(name).blocks[block].insts[position]
    }

    /// Finds the functions that can make their result in a place of their caller, until there are no more: one may give
    /// the place to a function whose result it returns.
    fn find_placed(&mut self) {
        let mut known = 0;
        loop {
            let names = self.found.iter().filter(|(_, found)| !found.returned.is_empty()).map(|(name, _)| name);
            let placed = names.map(|name| (name.clone(), Placed { at: self.turns(name), shapes: BTreeSet::new() }));
            self.placed = placed.filter(|(_, placed)| !placed.at.is_empty()).collect();
            // A function that has a place for one object keeps it, so there are only more of them.
            if self.placed.len() == known {
                break;
            }
            known = self.placed.len();
        }
        let mut is_new = true;
        while is_new {
            is_new = false;
            for name in self.placed.keys().cloned().collect::<Vec<_>>() {
                let shapes = self.shapes_of(&name);
                is_new |= shapes != self.placed[&name].shapes;
                self.placed.entry(name).or_default().shapes = shapes;
            }
        }
    }

    /// Where the function `name` makes the objects that take turns in one place.
    fn turns(&self, name: &str) -> Vec<Place> {
        let mut chosen: Vec<&Made> = Vec::new();
        for made in &self.found[name].returned {
            let is_placed = called(self.inst(name, made.at)).is_none_or(|function| self.placed.contains_key(function));
            if is_placed && chosen.iter().all(|other| made.takes_turns_with(other)) {
                chosen.push(made);
            }
        }
        chosen.iter().map(|made| made.at).collect()
    }

    /// The shapes known of the objects that the function `name` makes in that place.
    fn shapes_of(&self, name: &str) -> BTreeSet<(usize, u32)> {
        let (module, _) = self.places[name];
        let of = |at: &Place| match &self.inst(name, *at).op {
            Op::Alloc { ty: Type::Struct(shape), .. } => BTreeSet::from([(module, *shape)]),
            Op::Call { function, .. } => self.placed[function].shapes.clone(),
            _ => BTreeSet::new(),
        };
        self.placed[name].at.iter().flat_map(of).collect()
    }

    /// The calls of the function `name` that give a place of its frame.
    fn calls(&self, name: &str) -> Vec<Place> {
        let is_placed = |at: &Place| called(self.inst(name, *at)).is_some_and(|f| self.placed.contains_key(f));
        self.found[name].calls.iter().copied().filter(is_placed).collect()
    }

    /// The functions whose second version something calls.
    fn asked(&self) -> BTreeSet<String> {
        let mut asked = BTreeSet::new();
        let of = |name: &str, at: &[Place]| {
            at.iter().filter_map(|at| called(self.inst(name, *at)).map(str::to_owned)).collect::<Vec<_>>()
        };
        let mut pending: Vec<String> = self.found.keys().flat_map(|name| of(name, &self.calls(name))).collect();
        while let Some(name) = pending.pop() {
            if !asked.contains(&name) {
                pending.extend(of(&name, &self.placed[&name].at));
                asked.insert(name);
            }
        }
        asked
    }

    fn rewrite(&mut self) {
        let asked = self.asked();
        let mut made: Vec<(usize, Option<usize>, Function)> = Vec::new();
        for name in self.places.keys().cloned().collect::<Vec<_>>() {
            let calls = self.calls(&name);
            let (module, at) = self.places[&name];
            if asked.contains(&name) {
                made.push((module, None, self.version(&name, &calls, true)));
            }
            if !calls.is_empty() || !self.found[&name].own.is_empty() {
                made.push((module, Some(at), self.version(&name, &calls, false)));
            }
        }
        for (module, at, function) in made {
            let functions = &mut self.program.modules[module].functions;
            match at {
                Some(at) => functions[at] = function,
                None => functions.push(function),
            }
        }
    }

    /// The function `name` with its objects in its frame and a place for the results of `calls`; with `is_placed`, the
    /// version that makes its result in a place of its caller.
    fn version(&mut self, name: &str, calls: &[Place], is_placed: bool) -> Function {
        let module = self.places[name].0;
        let mut function = self.function(name).clone();
        let mut next = values_of(&function);
        for (block, position) in &self.found[name].own {
            if let Op::Alloc { region, .. } = &mut function.blocks[*block].insts[*position].op {
                *region = Region::Stack;
            }
        }
        if is_placed {
            let place = Value(next);
            next += 1;
            function.params.insert(0, Param { value: place, ty: Type::RawPtr });
            for (block, position) in self.placed[name].at.clone() {
                self.put_in(module, &mut function.blocks[block].insts[position].op, place);
            }
            function.name.push_str(PLACED);
        }
        // The last one first, since each one moves those after it.
        for (block, position) in calls.iter().rev() {
            let call = &mut function.blocks[*block].insts[*position];
            let (place, span) = (Value(next), call.span);
            next += 1;
            let types = self.types_of_result(module, called(call).unwrap_or_default());
            self.put_in(module, &mut call.op, place);
            let space = Inst { result: Some(place), op: Op::FrameSpace(types), unwind: None, span };
            function.blocks[*block].insts.insert(*position, space);
        }
        tidy(&mut function);
        function
    }

    /// The types of `module` that the second version of `function` makes.
    fn types_of_result(&mut self, module: usize, function: &str) -> Vec<Type> {
        let mut target = std::mem::take(&mut self.program.modules[module]);
        let mut types = Vec::new();
        for (from, shape) in &self.placed[function].shapes {
            let ty = Type::Struct(*shape);
            types.push(if *from == module { ty } else { import::ty(&self.program.modules[*from], &mut target, &ty) });
        }
        self.program.modules[module] = target;
        types
    }

    /// Makes `op`, an allocation or a call of `module`, put its object in `place`.
    fn put_in(&mut self, module: usize, op: &mut Op, place: Value) {
        match op {
            Op::Alloc { region, capacity, .. } => (*region, *capacity) = (Region::Place, Some(place)),
            Op::Call { function, args } => {
                let name = format!("{function}{PLACED}");
                let module = &mut self.program.modules[module];
                let is_here = module.functions.iter().any(|own| own.name == *function);
                if !is_here && module.signature_of(&name).is_none() {
                    let signature = module.signature_of(function).expect("a function that is called is declared");
                    let params = [Type::RawPtr].into_iter().chain(signature.params).collect();
                    let signature = rtc_ir::Signature { params, ..signature };
                    module.declarations.push(Declaration { name: name.clone(), signature });
                }
                args.insert(0, place);
                *function = name;
            }
            _ => {}
        }
    }
}
