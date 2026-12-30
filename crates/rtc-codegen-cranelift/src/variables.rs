//! Where Cranelift put the variables of a function (017 FR-002).

use rtc_codegen_common::dwarf::{Holder, Place, Register, Variable, Whereabouts};
use rtc_codegen_common::layout::ValueLayout;
use rtc_cranelift::ir::{StackSlot, ValueLabel};
use rtc_cranelift::module::Module as _;
use rtc_cranelift::{CompiledCode, LabelValueLoc, ValueLocRange};
use rtc_ir::Function;

use crate::func::Named;
use crate::object::ModuleCx;

/// The bytes from the frame pointer to the canonical address of the frame: the pointer of the caller and the address
/// that the call returns to.
const SETUP: i64 = 16;

/// The variables of `function`. `named` has the values that hold one, and `compiled` the places of their labels. The variables with one name and one type are one: a shadowed variable and
/// the one that hides it are never read at the same time. Those of each inlined call are apart.
pub(crate) fn of(cx: &ModuleCx<'_>, function: &Function, named: &[Named], compiled: &CompiledCode) -> Vec<Variable> {
    let mut out: Vec<Variable> = Vec::new();
    for local in &function.locals {
        let Some(Named { ty: held, first, slot, .. }) = named.iter().find(|named| named.value == local.value) else {
            continue;
        };
        let Some(ty) = cx.ir.type_at(held, &local.path) else { continue };
        // `const copy = parameter` holds the value of the parameter too, and comes after it.
        let first_of =
            function.locals.iter().find(|one| one.value == local.value && one.path.is_empty() && one.call == 0);
        let is_own = local.call == 0;
        let is_parameter =
            is_own && first_of == Some(local) && function.params.iter().any(|param| param.value == local.value);
        let count = u32::try_from(ValueLayout::of(cx.ir, held).parts.len()).unwrap_or_default();
        let scalars = match slot {
            Some(slot) => vec![in_frame(compiled, *first, *slot).into_iter().collect()],
            None => (*first..first + count).map(|label| places(cx, compiled, label)).collect(),
        };
        let holder = Holder { ty: held.clone(), path: local.path.clone(), scalars };
        let known = |known: &&mut Variable| known.call == local.call && known.name == local.name && known.ty == *ty;
        if let Some(known) = out.iter_mut().find(known) {
            known.is_parameter |= is_parameter;
            known.holders.push(holder);
        } else {
            let (name, call) = (local.name.clone(), local.call);
            out.push(Variable { name, ty: ty.clone(), is_parameter, call, holders: vec![holder] });
        }
    }
    out
}

/// The ranges of a label.
fn ranges(compiled: &CompiledCode, label: u32) -> &[ValueLocRange] {
    compiled.value_labels_ranges.get(&ValueLabel::from_u32(label)).map(Vec::as_slice).unwrap_or_default()
}

/// The place of the address of the object in `slot`, from where its first word, which has the label, is ready to the
/// end of the function.
fn in_frame(compiled: &CompiledCode, label: u32, slot: StackSlot) -> Option<Place> {
    let start = ranges(compiled, label).iter().map(|range| range.start).min()?;
    let frame = compiled.buffer.frame_layout()?;
    let offset = i64::from(frame.stackslots[slot].offset) - i64::from(frame.frame_to_fp_offset) - SETUP;
    Some(Place { start, end: compiled.buffer.total_size(), at: Whereabouts::FrameAddress(offset) })
}

/// The places of the scalar with this label.
fn places(cx: &ModuleCx<'_>, compiled: &CompiledCode, label: u32) -> Vec<Place> {
    let isa = cx.object.isa();
    let place = |loc| match loc {
        LabelValueLoc::Reg(register) => {
            let number = isa.map_regalloc_reg_to_dwarf(register).ok()?;
            Some(Whereabouts::Register(Register(number)))
        }
        LabelValueLoc::CFAOffset(offset) => Some(Whereabouts::Frame(offset)),
    };
    ranges(compiled, label)
        .iter()
        .filter_map(|range| Some(Place { start: range.start, end: range.end, at: place(range.loc)? }))
        .collect()
}
