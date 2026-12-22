//! The calls whose functions run where the call was (017 T013): an entry in the function that has the code for each one,
//! inside that of the call around it, with the code it takes and its variables.

use rt_dwarf::constants as dw;
use rt_dwarf::write::{Address, AttributeValue, Range, RangeList, UnitEntryId};
use rtc_ir::InlinedCall;

use super::{FunctionDebug, Unit};
use crate::names::{frame, symbol};
use crate::rt_lines::FunctionLines;

/// The code of each inlined call with that of the calls inside it, as offsets of its start and its end.
fn code(lines: &FunctionLines) -> Vec<Vec<(u32, u32)>> {
    let mut out: Vec<Vec<(u32, u32)>> = vec![Vec::new(); lines.inlined.len()];
    let ends = lines.rows.iter().skip(1).map(|row| row.offset).chain([lines.size]);
    for (row, end) in lines.rows.iter().zip(ends).filter(|(row, end)| row.offset < *end) {
        let mut call = row.call;
        while call > 0 {
            let index = call as usize - 1;
            match out[index].last_mut() {
                Some(last) if last.1 == row.offset => last.1 = end,
                _ => out[index].push((row.offset, end)),
            }
            call = lines.inlined[index].at.call;
        }
    }
    out
}

impl Unit<'_> {
    /// Adds the inlined calls of `function`, whose entry is `entry` and whose code starts at `start`, with their
    /// variables. A call without code has no entry.
    pub(super) fn inlined(&mut self, function: &FunctionDebug<'_>, entry: UnitEntryId, start: Address) {
        let mut entries: Vec<Option<UnitEntryId>> = vec![Some(entry)];
        for (call, code) in function.lines.inlined.iter().zip(code(function.lines)) {
            let around = entries[call.at.call as usize].filter(|_| !code.is_empty());
            entries.push(around.map(|around| self.call(call, around, &code, start)));
        }
        for variable in function.variables.iter().filter(|variable| variable.call > 0) {
            if let Some(entry) = entries[variable.call as usize] {
                self.variable(entry, variable, start);
            }
        }
    }

    fn call(&mut self, call: &InlinedCall, around: UnitEntryId, code: &[(u32, u32)], start: Address) -> UnitEntryId {
        let origin = self.origin(call);
        let ranges = code.iter().filter_map(|(from, to)| {
            let Address::Symbol { symbol, addend } = start else { return None };
            let begin = Address::Symbol { symbol, addend: addend + i64::from(*from) };
            Some(Range::StartLength { begin, length: u64::from(to - from) })
        });
        let ranges = self.dwarf.unit.ranges.add(RangeList(ranges.collect()));
        let entry = self.dwarf.unit.add(around, dw::DW_TAG_inlined_subroutine);
        let file = self.files.get(call.at.file as usize).copied();
        self.set(
            entry,
            [
                (dw::DW_AT_abstract_origin, AttributeValue::UnitRef(origin)),
                (dw::DW_AT_ranges, AttributeValue::RangeListRef(ranges)),
                (dw::DW_AT_call_file, AttributeValue::FileIndex(file)),
                (dw::DW_AT_call_line, AttributeValue::Udata(call.at.line.into())),
                (dw::DW_AT_call_column, AttributeValue::Udata(call.at.column.into())),
            ],
        );
        entry
    }

    /// The entry with the name and the declaration of the function of `call`, one for all its calls in the unit.
    fn origin(&mut self, call: &InlinedCall) -> UnitEntryId {
        if let Some(known) = self.origins.get(&call.function) {
            return *known;
        }
        let root = self.dwarf.unit.root();
        let entry = self.dwarf.unit.add(root, dw::DW_TAG_subprogram);
        let name = self.dwarf.strings.add(symbol(&call.function));
        let file = self.files.get(call.span.file as usize).copied();
        self.set(
            entry,
            [
                (dw::DW_AT_name, AttributeValue::StringRef(name)),
                (dw::DW_AT_inline, AttributeValue::Inline(dw::DW_INL_inlined)),
                (dw::DW_AT_decl_file, AttributeValue::FileIndex(file)),
                (dw::DW_AT_decl_line, AttributeValue::Udata(call.span.line.into())),
                (dw::DW_AT_decl_column, AttributeValue::Udata(call.span.column.into())),
                (dw::DW_AT_prototyped, AttributeValue::FlagPresent),
            ],
        );
        if frame(&call.function).hidden {
            self.set(entry, [(dw::DW_AT_artificial, AttributeValue::FlagPresent)]);
        }
        self.origins.insert(call.function.clone(), entry);
        entry
    }
}
