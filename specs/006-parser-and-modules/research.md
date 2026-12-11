# Research: 006 Parser and module graph

## R1. SWC as the parser

- Decision: `swc_ecma_parser` with TypeScript syntax, imported as `rtc-swc` from a pinned commit (D-051).
- Reason: the design document names it; it is written in Rust, parses TypeScript and JSX at hundreds of MB/s and keeps
  spans.

## R2. Columns in UTF-16 units

- Decision: diagnostics show UTF-16 columns.
- Reason: LSP positions and most editors count UTF-16 code units; the language server (064) can then pass positions
  unchanged.

## R3. JSON imports

- Decision: only with the import attribute `with { type: "json" }`.
- Reason: that is the ECMAScript syntax for JSON modules; it makes the intent explicit.

## R4. How SWC is imported and checked

- Decision: SWC v1.16.30 (commit `da79677`) is imported into one crate, `rtc-swc`, with a module per SWC crate
  (`atoms`, `common`, `ast`, `parser`, `codegen`, and with 043 `visit` and `minifier`, D-059), so the derive macros SWC writes as
  procedural macros become written code inside the crate. Only the code that rt calls is kept; what is left out is
  recorded in the inventory of `docs/origin.md`. The features of SWC are evaluated with all of them off but
  `typescript`, so the code for Flow, `tsrx`, `serde`, `arbitrary`, `shrink-to-fit`, the encoding, `tracing` and
  `stacker` is gone, and the in-source unit tests go with the test crates they use (`testing`, `swc_ecma_visit`).
- Replacements of the third-party crates: `once_cell`, `triomphe`, `hashbrown`, `new_debug_unreachable`,
  `rustc-hash` and `scoped-tls` by the standard library; `either` by a two-variant enum; `num-bigint` by the `BigInt`
  of `rt-jsnum`; `phf` and `seq-macro` by `match` and a `const` loop; `bitflags` by a `macro_rules!` with the
  methods in a trait; `is-macro`, `string_enum`, `from_variant`, `ast_node` and `swc_eq_ignore_macros` by impls
  written in the code (only the `is_*`, `as_*` and `expect_*` methods something calls); `unicode-id-start` by the
  `ID_Start` and `ID_Continue` ranges of the Unicode 16.0.0 tables of TeselaDB's regular expression engine
  (`teseladb-mql`); `hstr` by an `Atom` over `Arc<str>` and a WTF-8 string over bytes; `serde`, `tracing`, `url`,
  `anyhow`, `bytes-str`, `siphasher`, `unicode-width` and `stacker` are dropped with the code that used them (the stack
  that `stacker` grew is a large thread stack and the nesting limit of FR-003 instead), the
  source map and the error emitter included (rt keeps its own source map, FR-004, and maps errors to its codes,
  FR-003).
- The crate forbids `unsafe` like every crate outside the constitution's list: the input, the byte search and the
  lexer read through checked slices, and a lookup table replaces a pointer offset. It builds in edition 2024 with the
  lint configuration of its source (`clippy::all` and `unused` as errors, the thresholds of its `clippy.toml`); the
  findings SWC silenced with `allow` are fixed, and the inner module `parser::parser` is `parser::grammar`.
- rt's additions to the copy: the nesting limit (`MAX_DEPTH`, `SyntaxError::TooDeep` and `Parser::too_deep`, FR-003)
  and `SyntaxError::family`, the family of each error kind that `rtc-syntax` turns into a code; `SyntaxError` is not
  `non_exhaustive`, so that `match` lists every kind.
- Check: the AST types keep SWC's names and fields and derive `Debug`, so the pretty `Debug` text of a parse is the
  same in the original and in the copy. `crates/rtc-swc/tests/data/record.sh` builds the original from the pinned
  commit, with its own lock file, inside the Linux image and writes for each fixture of `crates/rtc-swc/tests/fixtures`
  (SWC's parser fixtures: TypeScript, the TypeScript compiler's cases, JSX, JavaScript, errors and recovery, 5,967
  files) the SHA-256 and the length of the text of the result, the recovered errors and the comments;
  `tests/swc_reference.rs` builds the same text with the copy and must match every one. SWC's JSON fixtures are not
  used: they need `serde`.
- Reason: the fixtures are SWC's verification of its parser; comparing with the original's own output checks every
  change of the copy (the dropped dependencies, the rewritten macros, the safe code) against real execution.
