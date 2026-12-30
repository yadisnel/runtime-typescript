//! The calls of `protobuf.schema` of `rt:encoding` (027 FR-005), whose text the compiler reads.

use rtc_types::ir::{Program, SymbolInfo};

/// The module with the function, by its name in the program.
const MODULE: &str = "rt:encoding/protobuf.ts";
const FUNCTION: &str = "schema";

/// Whether `symbol` is the function `protobuf.schema`.
#[must_use]
pub fn is_schema(program: &Program, symbol: &SymbolInfo) -> bool {
    symbol.name == FUNCTION && program.module(symbol.file).is_some_and(|module| module.name == MODULE)
}
