//! Cranelift: a code generator for x86_64 and aarch64. Build a function with [`frontend`], compile it with
//! [`Context`], and write object files with [`module`] and [`object`].
#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet, hash_map};

/// Type alias for a hash map that uses the Fx hashing algorithm.
pub type FxHashMap<K, V> = HashMap<K, V, crate::rustc_hash::FxBuildHasher>;
/// Type alias for a hash set that uses the Fx hashing algorithm.
pub type FxHashSet<V> = HashSet<V, crate::rustc_hash::FxBuildHasher>;

pub use crate::context::Context;
pub use crate::value_label::{LabelValueLoc, ValueLabelsRanges, ValueLocRange};
pub use crate::verifier::verify_function;
pub use crate::write::write_function;
pub use rt_dwarf as gimli;

/// Checks the types of a trace message without formatting it: rt has no logger.
macro_rules! trace {
    ($($tt:tt)*) => {
        if false {
            let _ = format_args!($($tt)*);
        }
    };
}
pub(crate) use trace;

// Pull in generated the `isle_numerics_methods` macro.
include!(concat!(env!("OUT_DIR"), "/isle_numerics.rs"));

pub mod assembler;
pub mod bforest;
pub mod bitset;
pub mod control;
pub mod entity;
pub mod frontend;
pub mod module;
pub mod object;
#[cfg(test)]
mod random;
pub mod regalloc2;
mod rustc_hash;
#[path = "../../rtc-cranelift-gen/src/shared/mod.rs"]
mod shared;
mod smallvec;
pub mod target_lexicon;

#[macro_use]
mod machinst;

pub mod binemit;
pub mod cursor;
pub mod data_value;
pub mod dbg;
pub mod dominator_tree;
pub mod flowgraph;
pub mod ir;
pub mod isa;
pub mod loop_analysis;
pub mod post_dominator_tree;
pub mod print_errors;
pub mod settings;
pub mod traversals;
pub mod verifier;
pub mod write;

pub use crate::entity::packed_option;
pub use crate::machinst::buffer::{
    ExceptionContextLoc, MachCallSite, MachCallSiteItem, MachExceptionHandler, MachReloc,
    MachSrcLoc, MachTextSectionBuilder, MachTrap, OpenPatchRegion, PatchRegion, RelocTarget,
};
pub use crate::machinst::buffers::{MachBuffers, MachConstantRef, MachConstantsFinalized};
pub use crate::machinst::{
    CallInfo, CompiledCode, CompiledCodeStencil, FrameLayout, LabelOrOffset, MachBuffer,
    MachBufferDebugTagList, MachBufferFinalized, MachBufferFrameLayout, MachDebugTagPos, MachInst,
    MachInstEmit, MachInstEmitState, MachLabel, RealReg, Reg, RegClass, RelocDistance,
    TextSectionBuilder, VCodeConstant, VCodeConstantData, VCodeConstants, VCodeInst, Writable,
};

mod alias_analysis;
mod branch_to_trap;
mod constant_hash;
mod context;
mod ctxhash;
mod egraph;
mod inst_predicates;
mod isle_prelude;
mod nan_canonicalization;
mod opts;
mod ranges;
mod remove_constant_phis;
mod result;
mod scoped_hash_map;
mod take_and_replace;
mod unreachable_code;
mod value_label;

pub use crate::result::{CodegenError, CodegenResult, CompileError};
pub use crate::take_and_replace::TakeAndReplace;
