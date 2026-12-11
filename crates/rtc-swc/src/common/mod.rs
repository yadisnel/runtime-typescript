//! The parts of `swc_common` at `da79677` that SWC's AST and parser use: positions, comments, the parser's input,
//! `Take` and the part of the source map the code generator uses (006 research R4). The error emitter, hygiene marks
//! and the serialization helpers are left out: rt reports errors with its own codes (006 FR-003) and keeps its own source map (006 FR-004).

pub mod comments;
pub mod input;
mod pos;
pub mod source_map;
pub mod sync;
pub mod util;

pub use self::pos::{BytePos, DUMMY_SP, Span, Spanned, SyntaxContext};
pub use self::source_map::{
    LineCol, SourceFile, SourceMap, SourceMapper, SourceMapperDyn, SpanSnippetError,
};

/// The hash map of the original, `rustc-hash`'s `FxHashMap`; here the standard one.
pub type FxHashMap<K, V> = std::collections::HashMap<K, V>;
