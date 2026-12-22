//! The runtime functions the lowering calls, with the signatures of 010 (`contracts/api-rt-abi.md`).

use rtc_ir::{Module, Op, RuntimeFunction, Signature, Type};

/// The region argument of a runtime function that allocates in the heap.
pub(crate) const REGION_HEAP: i64 = 0;

/// What a runtime function takes and gives.
struct Entry {
    name: &'static str,
    params: &'static [Type],
    ret: Type,
    safepoint: bool,
    nothrow: bool,
}

const ENTRIES: &[Entry] = &[
    Entry {
        name: "rt_string_concat",
        params: &[Type::Str, Type::Str, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry {
        name: "rt_number_to_string",
        params: &[Type::F64, Type::I32, Type::I8],
        ret: Type::Str,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_string_to_number", params: &[Type::Str], ret: Type::F64, safepoint: false, nothrow: true },
    Entry {
        name: "rt_bigint_compare",
        params: &[Type::BigInt, Type::BigInt],
        ret: Type::I32,
        safepoint: false,
        nothrow: true,
    },
    Entry { name: "rt_tdz_fail", params: &[Type::Str], ret: Type::Void, safepoint: true, nothrow: false },
    Entry {
        name: "rt_index_gap_fail",
        params: &[Type::I64, Type::I64],
        ret: Type::Void,
        safepoint: true,
        nothrow: false,
    },
    Entry { name: "rt_null_assertion_fail", params: &[], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_stack_check", params: &[], ret: Type::Void, safepoint: true, nothrow: false },
    Entry { name: "rt_error_capture", params: &[Type::Ptr], ret: Type::Void, safepoint: true, nothrow: true },
];

/// Whether `op` can throw.
pub(crate) fn can_throw(op: &Op) -> bool {
    match op {
        Op::CallRuntime { function, .. } => ENTRIES.iter().any(|e| e.name == function && !e.nothrow),
        op => op.may_throw(),
    }
}

/// Declares the runtime function `name` in `module`, once, and gives the type of its result.
///
/// # Panics
///
/// When the table has no such function: a defect of the lowering.
pub(crate) fn declare(module: &mut Module, name: &str) -> Type {
    let entry = ENTRIES.iter().find(|e| e.name == name).expect("a function of the table");
    if module.runtime_function(name).is_none() {
        module.runtime.push(RuntimeFunction {
            name: name.to_owned(),
            signature: Signature { params: entry.params.to_vec(), ret: entry.ret.clone() },
            safepoint: entry.safepoint,
            nothrow: entry.nothrow,
        });
    }
    entry.ret.clone()
}

#[cfg(test)]
mod tests {
    use super::ENTRIES;

    #[test]
    fn a_function_throws_when_its_contract_lets_an_exception_out() {
        let contract = include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi.md");
        for entry in ENTRIES {
            let line = contract.lines().find(|line| line.contains(&format!("fn {}(", entry.name)));
            let line = line.expect("a function of the contract");
            assert_eq!(entry.nothrow, !line.contains("\"C-unwind\""), "{}", entry.name);
        }
    }
}
