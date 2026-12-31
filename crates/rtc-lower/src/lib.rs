//! The lowering of the typed IR to the IR, one module per family of constructs.
//!
//! The result of an expression has the IR type of the checker's type at that place, after narrowing; a value is
//! converted where the program moves it to a place of another type: an assignment, an argument, a `return`.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use rtc_analysis::Analysis;
use rtc_analysis::parallel::{Here, Workers};
use rtc_swc::common::{BytePos, Span};
use rtc_types::File;
use rtc_types::ir::SymbolId;

pub use comptime::{CHANGING, Call as ComptimeCall, Evaluated, PREPARE, is_library};

mod alloc;
mod any_values;
mod arena_check;
mod array_reads;
mod array_views;
mod arrays;
mod asked;
mod assign;
pub mod async_sm;
mod awaits;
mod body;
mod buffers;
mod building;
mod builtins_object;
mod calls;
mod captures;
mod casts;
mod chains;
mod class_code;
mod class_env;
mod classes;
mod closures;
mod comparable;
mod comptime;
mod constants;
mod construct;
mod context;
mod convert;
pub mod coverage;
mod cursors;
mod decorators;
mod delegates;
mod destructure;
mod dispatch;
mod disposal;
mod dynamic;
mod enums;
mod exceptions;
mod exprs;
mod ffi;
pub mod frames;
mod function_identity;
mod function_members;
mod function_objects;
mod functions;
mod fused;
mod generators;
mod generic_closures;
mod guards;
mod hash;
mod hashable;
mod import_meta;
mod indexed;
mod inherited;
pub mod inline;
mod instances;
mod integers;
mod iter;
mod iterable_views;
mod iterators;
mod json_codegen;
mod json_decode;
mod keys;
mod kinds;
mod known_members;
mod known_shapes;
mod library_tests;
mod list_objects;
mod list_walks;
mod lists;
mod literal_accessors;
mod locals;
mod matches;
mod math;
pub mod module_functions;
pub mod module_numbers;
mod modules;
mod new_target;
mod num_intrinsics;
mod object_tags;
mod objects;
mod operators;
mod other_results;
mod overflow;
mod overloads;
mod owned_members;
mod pack_codegen;
mod places;
pub mod preempt;
mod primitives;
mod promise_members;
mod promise_reads;
mod promises;
mod proto_schema;
mod receivers;
mod records;
mod recursive;
mod rests;
mod rows;
mod runtime;
mod shape_walk;
mod shared_bytes;
mod shared_values;
mod shown;
mod spreads;
mod ssa;
pub mod stack_check;
mod stack_places;
mod stale_reads;
mod statics;
mod stmts;
mod strings;
mod symbols;
mod tagged;
mod text;
mod text_format;
mod text_patterns;
mod thenables;
mod time_literals;
mod told;
mod tuple_lists;
mod tuple_members;
mod tuple_reads;
mod tuple_views;
mod types;
mod unforeseen;
mod union_places;
mod union_receivers;
mod unknown_numbers;
pub mod unread;
mod unset;
mod validate_gen;
mod validate_make;
mod validate_texts;
mod validate_wide;
mod views;
mod weak;
mod wholes;

/// What the build asks of the lowering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Whether it is a release build, which has no `debugger` traps and whose integers wrap.
    pub release: bool,
    /// The modules whose code tells the runtime the places that it goes through.
    pub coverage: coverage::Counted,
    /// Whether the build runs functions of the program besides its calls of `comptime`.
    pub runs: bool,
}

/// A construct the lowering has no rule for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported {
    /// The index of its file.
    pub file: usize,
    /// Its place in the file.
    pub span: Span,
    /// What it is.
    pub what: String,
}

impl Unsupported {
    /// Where it starts and ends in the text of its file.
    #[must_use]
    pub const fn place(&self) -> (u32, u32) {
        // The parser counts from 1.
        (self.span.lo.0 - 1, self.span.hi.0 - 1)
    }
}

/// The IR of a program.
#[derive(Clone, Debug, Default)]
pub struct Lowered {
    /// The program, without the functions that hold an unsupported construct.
    pub program: rtc_ir::Program,
    /// The constructs without a rule.
    pub unsupported: Vec<Unsupported>,
    /// The calls that [`inline::run`] inlines.
    pub inlined: inline::Marks,
    /// The functions that give what the calls of `comptime` give.
    pub evaluated: Vec<Evaluated>,
}

/// Lowers the program that `analysis` is of, the checked program of `files`, which has no errors.
#[must_use]
pub fn lower(analysis: Analysis<'_>, files: &[File<'_>], options: Options) -> Lowered {
    lower_with(analysis, files, options, (&[], &Here))
}

/// The same for a program with `calls` of `comptime`: each one calls a function of its own, which the build runs. The
/// modules are lowered by `workers`, and the result does not depend on them.
#[must_use]
pub fn lower_with(
    analysis: Analysis<'_>,
    files: &[File<'_>],
    options: Options,
    (calls, workers): (&[ComptimeCall], &dyn Workers),
) -> Lowered {
    let program = analysis.model.program;
    let declared = program.symbols.iter().enumerate();
    let symbols: HashMap<(usize, Span), SymbolId> = declared.map(|(id, s)| ((s.file, s.decl), id)).collect();
    let mut lowered = modules::lower(analysis, files, (options, calls, workers), &symbols);
    for one in &mut lowered.unsupported {
        if let Some(text) = program.rewritten.get(&one.file) {
            let before = |at: BytePos| BytePos(text.before(at.0.saturating_sub(1)) + 1);
            one.span = Span { lo: before(one.span.lo), hi: before(one.span.hi).max(before(one.span.lo)) };
        }
    }
    lowered
}
