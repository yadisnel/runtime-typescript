//! The functions of the runtime (010) that the generated code calls without the IR naming them.

use crate::layout::Scalar;

/// Declares the runtime functions (010) the back ends call by themselves.
macro_rules! runtime {
    ($($variant:ident = $name:literal($($param:ident),*) $(-> $ret:ident)?,)*) => {
        /// A runtime function.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Runtime {
            $(
                #[doc = concat!("`", $name, "`.")]
                $variant,
            )*
        }

        impl Runtime {
            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// Its symbol.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            /// Its parameters.
            #[must_use]
            pub const fn params(self) -> &'static [Scalar] {
                match self { $(Self::$variant => &[$(Scalar::$param,)*],)* }
            }

            /// Its result, when it has one.
            #[must_use]
            pub const fn result(self) -> &'static [Scalar] {
                match self { $(Self::$variant => &[$(Scalar::$ret)?],)* }
            }
        }
    };
}

runtime! {
    AllocHeap = "rt_alloc_heap"(I32, I32) -> I64,
    AllocArena = "rt_alloc_arena"(I32, I32) -> I64,
    AllocBeside = "rt_alloc_beside"(I32, I32, I64) -> I64,
    AllocArray = "rt_alloc_array"(I32, I32, I32, I64, I8) -> I64,
    ArrayGrow = "rt_array_grow"(I64, I32, I32, I64),
    WriteBarrier = "rt_write_barrier"(I64, I64, I64),
    StringCompare = "rt_string_compare"(I64, I64) -> I32,
    StringEquals = "rt_string_equals"(I64, I64) -> I8,
    NumberRemainder = "rt_number_remainder"(F64, F64) -> F64,
    NumberPower = "rt_number_power"(F64, F64) -> F64,
    NumberToInt32 = "rt_number_to_int32"(F64) -> I32,
    Throw = "rt_throw"(I64),
    CheckedCastFail = "rt_checked_cast_fail"(I32, I32),
    Catch = "rt_catch"(I64) -> I64,
    OverflowFail = "rt_overflow_fail"(),
    DivZeroFail = "rt_div_zero_fail"(),
    NeedPreempt = "rt_need_preempt"() -> I8,
    PreemptYield = "rt_preempt_yield"(),
    PromiseNew = "rt_promise_new"(I32, I8) -> I64,
    PromiseResolve = "rt_promise_resolve"(I64, I64),
    PromiseReject = "rt_promise_reject"(I64, I64),
    Await = "rt_await"(I64, I64, I64),
}

#[cfg(test)]
mod tests {
    use super::{Runtime, Scalar};

    /// The scalar of a type of the contract.
    fn scalar(ty: &str) -> Scalar {
        match ty.trim() {
            "bool" | "u8" => Scalar::I8,
            "u32" | "i32" => Scalar::I32,
            "f64" => Scalar::F64,
            _ => Scalar::I64,
        }
    }

    #[test]
    fn the_signatures_are_those_of_the_contract() {
        let contracts = [
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-numbers.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-strings.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-turns.md"),
        ];
        for function in Runtime::ALL {
            let start = format!("fn {}(", function.name());
            let mut lines = contracts.iter().flat_map(|contract| contract.lines());
            let line = lines.find_map(|line| line.split_once(&start)).expect("a function of the contract").1;
            let (params, result) = line.rsplit_once(')').expect("its parameters");
            let params: Vec<Scalar> =
                params.split(", ").filter_map(|p| p.split_once(": ")).map(|(_, ty)| scalar(ty)).collect();
            let result = result.trim_end_matches(';').strip_prefix(" -> ").filter(|ty| *ty != "!").map(scalar);
            assert_eq!((function.params(), function.result()), (&*params, result.as_slice()), "{function:?}");
        }
    }
}
