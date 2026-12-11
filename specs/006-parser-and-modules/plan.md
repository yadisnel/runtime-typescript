# Implementation plan: 006 Parser and module graph

**Branch**: `006-parser-and-modules` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

`rtc-syntax` wraps SWC: one parse function per file returning the AST, the comments and the errors mapped to rt codes,
with a source map from byte offsets to UTF-16 lines and columns. `rtc-resolve` builds the graph from the entry points,
resolving with the contract's rules and hashing modules. Both are libraries without I/O: file access goes through a
`SourceProvider` trait implemented by the driver, so the tests run on in-memory projects on macOS.

## Technical context

- Language: Rust; SWC imported as `rtc-swc` (D-051).
- Testing: syntax and resolution corpora, property tests on the source map, a benchmark on `examples/modules-200`.
- Platform: host Linux, and macOS natively (no I/O).

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | npm and Node schemes rejected with alternatives |
| II. One core | n/a | Compiler |
| III. One compiler | Complies | One graph for every build mode |
| IV. Linux | Complies | |
| V. Batteries | Complies | Diagnostics point to `rt:*` modules |
| VI. Secure | Complies | No access outside the project and toolchain |
| VII. Verification first | Complies | Corpora first |
| VIII. Performance | Complies | SC-002, SC-003 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | |

## Structure

```text
crates/rtc-syntax/src/{lib.rs, parse.rs, codes.rs, source_map.rs, ext.rs, imports.rs, json.rs}
crates/rtc-resolve/src/{lib.rs, codes.rs, provider.rs, specifier.rs, rules.rs, entries.rs, routes.rs, graph.rs, hash.rs}
crates/rtc-resolve/data/{npm-top.txt, npm-alternatives.toml}
crates/rtc-tests/syntax/  crates/rtc-tests/resolve/
crates/rtc-swc/
fuzz/targets/{ts_parser.rs, module_resolution.rs}
```

## Performance budget

SC-002 (50 MB/s per core), SC-003 (150 ms for 200 modules).

## Complexity tracking

None.
