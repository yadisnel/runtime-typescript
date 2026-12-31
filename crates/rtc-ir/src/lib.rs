//! rt's typed intermediate representation (`contracts/ir-types.md`): the point where the server and the client
//! meet. The lowering produces it, and Cranelift, LLVM and the island emitter read it. The crate has the types and the
//! instructions, the text format with its printer and its parser, and the verifier every pass runs.

#![forbid(unsafe_code)]

pub mod cfg;
pub mod constant;
pub mod func;
pub mod import;
pub mod inst;
mod lexer;
mod op_parser;
pub mod parser;
pub mod printer;
pub mod regions;
pub mod text;
pub mod types;
pub mod typing;
mod uses;
pub mod verify;

pub use constant::{Constant, ConstantObject, Item};
pub use func::{
    Block, Declaration, Field, Function, Global, Initializers, InlinedCall, Local, Module, Param, Program,
    RuntimeFunction, Shape, Slot, Span, Suspends, UNKNOWN_ARRAY, Vtable, is_of_library,
};
pub use inst::{BlockId, Edge, Inst, Op, Value};
pub use types::{Signature, Type};
