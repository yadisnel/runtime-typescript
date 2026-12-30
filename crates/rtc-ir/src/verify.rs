//! The verifier (009 FR-003, `contracts/ir-types.md`): every pass runs it in development builds of the compiler, so
//! a defect of a pass is found where it is made.

use std::collections::HashSet;
use std::fmt::Display;

use crate::cfg::{Cfg, Definitions};
use crate::func::{Function, Module, Shape, Vtable};
use crate::inst::{BlockId, Inst, Op};
use crate::printer::{print_inst, print_place};
use crate::regions::Regions;
use crate::types::{Signature, Type};
use crate::typing::Typing;

/// What is wrong in a module, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    /// The function and, inside it, the block; a declaration names itself in the message.
    pub place: String,
    /// What is wrong.
    pub message: String,
}

impl Display for VerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.place, self.message)
    }
}

impl std::error::Error for VerifyError {}

/// Checks `module`. The functions are checked only when the declarations are right, and the instructions of a function
/// only when its blocks are.
///
/// # Errors
///
/// Everything that is wrong, in the order of the text.
pub fn verify(module: &Module) -> Result<(), Vec<VerifyError>> {
    let mut errors = declarations(module);
    if errors.is_empty() {
        errors.extend(module.functions.iter().flat_map(|f| function(module, f)));
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Checks `module` after the preemption pass: what [`verify`] checks, and that every loop polls the reactor on every
/// way around it (FR-012), which is where the collector can stop it too (FR-013).
///
/// # Errors
///
/// What [`verify`] finds or, when it finds nothing, the first block of each function that a loop goes through without a
/// poll.
pub fn verify_scheduled(module: &Module) -> Result<(), Vec<VerifyError>> {
    verify(module)?;
    let unpolled = module.functions.iter().filter_map(|function| {
        let block = Cfg::new(function).unpolled_loop(function)?;
        let place = format!("@{} block{block}", function.name);
        Some(VerifyError { place, message: "a loop goes through it without a `preempt_check`".to_owned() })
    });
    let errors: Vec<VerifyError> = unpolled.collect();
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// The errors met at one place.
struct Errors {
    place: String,
    found: Vec<VerifyError>,
}

impl Errors {
    fn at(place: String) -> Self {
        Self { place, found: Vec::new() }
    }

    fn add(&mut self, message: impl Into<String>) {
        self.found.push(VerifyError { place: self.place.clone(), message: message.into() });
    }

    fn require(&mut self, condition: bool, message: impl FnOnce() -> String) {
        if !condition {
            self.add(message());
        }
    }
}

/// The shapes and unions that `ty` names and `module` does not have.
fn missing_types(module: &Module, ty: &Type) -> Vec<String> {
    let mut out = Vec::new();
    ty.visit(&mut |part| {
        let known = match part {
            Type::Struct(id) => (*id as usize) < module.shapes.len(),
            Type::Union(id) => (*id as usize) < module.unions.len(),
            _ => true,
        };
        if !known {
            out.push(format!("{part} is not declared"));
        }
    });
    out
}

fn declarations(module: &Module) -> Vec<VerifyError> {
    let mut out = Vec::new();
    let mut check = |place: String, types: Vec<&Type>, rest: &mut dyn FnMut(&mut Errors)| {
        let mut errors = Errors::at(place);
        types.into_iter().flat_map(|ty| missing_types(module, ty)).for_each(|e| errors.add(e));
        if errors.found.is_empty() {
            rest(&mut errors);
        }
        out.append(&mut errors.found);
    };
    for (id, item) in module.shapes.iter().enumerate() {
        let types = item.fields.iter().map(|f| &f.ty).collect();
        check(format!("shape {id}"), types, &mut |errors| shape(module, id, item, errors));
    }
    for (id, members) in module.unions.iter().enumerate() {
        check(format!("union {id}"), members.iter().collect(), &mut |errors| {
            let nested = members.iter().any(|m| matches!(m, Type::Union(_) | Type::Void));
            errors.require(!nested, || "a member is a union or `void`".to_owned());
        });
    }
    for (id, item) in module.vtables.iter().enumerate() {
        let types = item.slots.iter().flat_map(|s| parts(&s.signature)).collect();
        check(format!("vtable {id}"), types, &mut |errors| vtable(module, id, item, errors));
    }
    for (id, constant) in module.constants.iter().enumerate() {
        check(format!("constant {id}"), constant.objects.iter().map(|object| &object.ty).collect(), &mut |errors| {
            constant.problems(module).into_iter().for_each(|error| errors.add(error));
        });
    }
    for (id, global) in module.globals.iter().enumerate() {
        check(format!("global {id}"), vec![&global.ty], &mut |_| {});
    }
    for item in &module.declarations {
        check(format!("declare @{}", item.name), parts(&item.signature), &mut |_| {});
    }
    for item in &module.runtime {
        check(format!("runtime {}", item.name), parts(&item.signature), &mut |_| {});
    }
    let names = module.functions.iter().map(|f| &f.name).chain(module.declarations.iter().map(|d| &d.name));
    let mut seen = HashSet::new();
    for name in names {
        let new = seen.insert(name);
        check(format!("@{name}"), Vec::new(), &mut |errors| {
            errors.require(new, || "it is declared twice".to_owned());
        });
    }
    out
}

/// The types of a signature.
fn parts(signature: &Signature) -> Vec<&Type> {
    signature.params.iter().chain([&signature.ret]).collect()
}

fn shape(module: &Module, id: usize, shape: &Shape, errors: &mut Errors) {
    if let Some(vtable) = shape.vtable {
        errors.require((vtable as usize) < module.vtables.len(), || format!("there is no vtable {vtable}"));
    }
    let Some(base) = shape.extends else { return };
    if base as usize >= id {
        return errors.add(format!("its superclass, the shape {base}, is not before it"));
    }
    let inherited = shape.fields.starts_with(&module.shapes[base as usize].fields);
    errors.require(inherited, || format!("it does not start with the fields of the shape {base}"));
}

fn vtable(module: &Module, id: usize, vtable: &Vtable, errors: &mut Errors) {
    for slot in &vtable.slots {
        errors.require(!slot.signature.params.is_empty(), || format!("the slot {} has no receiver", slot.name));
        let Some(function) = &slot.function else { continue };
        let found = module.signature_of(function);
        errors.require(found.as_ref().is_some_and(|found| found.is_held_as(&slot.signature)), || {
            let found = found.map_or_else(|| "not declared".to_owned(), |s| s.to_string());
            format!("the slot {} takes {}, but @{function} is {found}", slot.name, slot.signature)
        });
    }
    let Some(base) = vtable.extends else { return };
    if base as usize >= id {
        return errors.add(format!("the vtable {base} it extends is not before it"));
    }
    let inherited = &module.vtables[base as usize].slots;
    // The receiver of an override is the subclass; the rest of its signature is that of the overridden method.
    let call =
        |s: &crate::Slot| (s.name.clone(), s.signature.params.get(1..).map(<[_]>::to_vec), s.signature.ret.clone());
    let starts =
        vtable.slots.len() >= inherited.len() && inherited.iter().zip(&vtable.slots).all(|(a, b)| call(a) == call(b));
    errors.require(starts, || format!("it does not start with the slots of the vtable {base}"));
}

fn function(module: &Module, function: &Function) -> Vec<VerifyError> {
    let mut errors = Errors::at(format!("@{}", function.name));
    let signature = function.signature();
    parts(&signature).into_iter().flat_map(|ty| missing_types(module, ty)).for_each(|e| errors.add(e));
    if let Some(suspends) = function.suspends {
        let ret = &function.ret;
        let (kind, gives, fits) = match suspends.promise {
            Some(_) => ("an `async` function", "a promise", matches!(ret, Type::Promise(_))),
            None => ("a generator", "a function", matches!(ret, Type::Closure(_))),
        };
        errors.require(fits, || format!("{kind} returns {ret}, not {gives}"));
    }
    for (known, call) in (0..).zip(&function.inlined) {
        for span in [call.span, call.at] {
            errors.require((span.file as usize) < module.files.len(), || {
                format!("the inlined call of @{} has a span without a file", call.function)
            });
            errors.require(span.call <= known, || {
                format!(
                    "the inlined call of @{} is inside the call {}, which is not before it",
                    call.function, span.call
                )
            });
        }
    }
    let calls = function.inlined.len();
    for local in &function.locals {
        errors.require(local.call as usize <= calls, || {
            format!("the variable `{}` is of the inlined call {}, which does not exist", local.name, local.call)
        });
    }
    errors.require(!function.blocks.is_empty(), || "it has no blocks".to_owned());
    for (id, block) in function.numbered_blocks() {
        errors.place = format!("@{} {id}", function.name);
        structure(module, function, id, &mut errors);
        let types = block.params.iter().map(|p| &p.ty).chain(block.insts.iter().flat_map(|i| named_types(&i.op)));
        types.flat_map(|ty| missing_types(module, ty)).for_each(|e| errors.add(e));
    }
    if errors.found.is_empty() {
        values(module, function, &mut errors);
    }
    errors.found
}

/// The types an instruction writes in its text.
fn named_types(op: &Op) -> &[Type] {
    match op {
        Op::Convert { ty, .. } | Op::Alloc { ty, .. } | Op::PromiseNew { ty, .. } => std::slice::from_ref(ty),
        Op::FrameSpace(types) => types,
        _ => &[],
    }
}

/// Checks what a block needs before its values can be followed.
fn structure(module: &Module, function: &Function, id: BlockId, errors: &mut Errors) {
    let block = &function.blocks[id.0 as usize];
    errors.require(id.0 > 0 || block.params.is_empty(), || "the entry block has parameters".to_owned());
    match block.insts.last() {
        Some(last) if last.op.is_terminator() => {}
        _ => errors.add("it does not end in a terminator"),
    }
    for (position, inst) in block.insts.iter().enumerate() {
        let text = print_inst(inst);
        let middle = inst.op.is_terminator() && position + 1 < block.insts.len();
        errors.require(!middle, || format!("`{text}` is a terminator in the middle of the block"));
        errors
            .require((inst.span.file as usize) < module.files.len(), || format!("`{text}` has a span without a file"));
        errors.require(inst.span.call as usize <= function.inlined.len(), || {
            format!("`{text}` is of the inlined call {}, which does not exist", inst.span.call)
        });
        for edge in inst.all_edges() {
            let known = (edge.block.0 as usize) < function.blocks.len();
            errors.require(known, || format!("`{text}` goes to {}, which does not exist", edge.block));
            errors.require(edge.block.0 > 0, || format!("`{text}` goes to the entry block"));
        }
    }
}

/// Checks the values of a function whose blocks are right: their definitions, then their types and their regions.
fn values(module: &Module, function: &Function, errors: &mut Errors) {
    let cfg = Cfg::new(function);
    let definitions = Definitions::new(function, &cfg);
    let place = |block: usize| format!("@{} block{block}", function.name);
    for (block, value) in &definitions.repeated {
        errors.place = place(*block);
        errors.add(format!("{value} is defined twice"));
    }
    for (block, data) in function.blocks.iter().enumerate() {
        errors.place = place(block);
        if !cfg.is_reachable(block) {
            errors.add("no path reaches it");
            continue;
        }
        for (position, inst) in data.insts.iter().enumerate() {
            for value in inst.uses() {
                let message = if !definitions.is_defined(value) {
                    "is not defined"
                } else if !definitions.reaches(&cfg, value, block, position) {
                    "is used before its definition"
                } else {
                    continue;
                };
                errors.add(format!("{value} {message} in `{}`", print_inst(inst)));
            }
        }
    }
    if !errors.found.is_empty() {
        return;
    }
    let regions = Regions::new(function);
    let mut typing = Typing::new(module, function);
    for block in cfg.blocks_in_order() {
        errors.place = place(block);
        for inst in &function.blocks[block].insts {
            if !instruction(module, &mut typing, &regions, inst, errors) {
                return;
            }
        }
    }
    errors.place = format!("@{}", function.name);
    for local in &function.locals {
        let found = typing.of(local.value).map(|ty| module.type_at(ty, &local.path).is_some());
        errors.require(found == Ok(true), || format!("the variable `{}` is not at {}", local.name, print_place(local)));
    }
}

/// Checks one instruction and records the type of its value; false when it has none to record, and the uses of the
/// value cannot be checked.
fn instruction(module: &Module, typing: &mut Typing<'_>, regions: &Regions, inst: &Inst, errors: &mut Errors) -> bool {
    let checked = typing.check(inst).and_then(|ty| {
        let is_collected = |value| typing.of(value).is_ok_and(|ty| module.is_collected(ty));
        regions.check(inst, is_collected).map(|()| ty)
    });
    match checked {
        Ok(ty) => {
            if let Some(value) = inst.result {
                typing.define(value, ty);
            }
            true
        }
        Err(message) => {
            errors.add(format!("{message} in `{}`", print_inst(inst)));
            inst.result.is_none()
        }
    }
}
