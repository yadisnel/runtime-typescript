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
