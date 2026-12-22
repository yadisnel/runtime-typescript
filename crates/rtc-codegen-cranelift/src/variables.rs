//! Where Cranelift put the variables of a function (017 FR-002).

use rtc_codegen_common::dwarf::{Holder, Place, Register, Variable, Whereabouts};
use rtc_codegen_common::layout::ValueLayout;
use rtc_cranelift::ir::ValueLabel;
use rtc_cranelift::module::Module as _;
use rtc_cranelift::{LabelValueLoc, ValueLabelsRanges};
use rtc_ir::{Function, Type, Value};

use crate::object::ModuleCx;

/// The variables of `function`. `named` has the type of each value that holds one and the label of its first scalar,
/// and `ranges` the places of each label. The variables with one name and one type are one: a shadowed variable and
/// the one that hides it are never read at the same time. Those of each inlined call are apart.
pub(crate) fn of(
    cx: &ModuleCx<'_>,
    function: &Function,
    named: &[(Value, Type, u32)],
    ranges: &ValueLabelsRanges,
) -> Vec<Variable> {
    let mut out: Vec<Variable> = Vec::new();
    for local in &function.locals {
        let Some((_, held, first)) = named.iter().find(|(value, ..)| *value == local.value) else { continue };
        let Some(ty) = cx.ir.type_at(held, &local.path) else { continue };
        // `const copy = parameter` holds the value of the parameter too, and comes after it.
        let first_of =
            function.locals.iter().find(|one| one.value == local.value && one.path.is_empty() && one.call == 0);
        let is_own = local.call == 0;
        let is_parameter =
            is_own && first_of == Some(local) && function.params.iter().any(|param| param.value == local.value);
        let count = u32::try_from(ValueLayout::of(cx.ir, held).parts.len()).unwrap_or_default();
        let scalars = (*first..first + count).map(|label| places(cx, ranges, label)).collect();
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

/// The places of the scalar with this label.
fn places(cx: &ModuleCx<'_>, ranges: &ValueLabelsRanges, label: u32) -> Vec<Place> {
    let isa = cx.object.isa();
    let ranges = ranges.get(&ValueLabel::from_u32(label)).map(Vec::as_slice).unwrap_or_default();
    let place = |loc| match loc {
        LabelValueLoc::Reg(register) => {
            let number = isa.map_regalloc_reg_to_dwarf(register).ok()?;
            Some(Whereabouts::Register(Register(number)))
        }
        LabelValueLoc::CFAOffset(offset) => Some(Whereabouts::Frame(offset)),
    };
    ranges
        .iter()
        .filter_map(|range| Some(Place { start: range.start, end: range.end, at: place(range.loc)? }))
        .collect()
}
