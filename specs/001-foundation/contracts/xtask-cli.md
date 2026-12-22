# Contract: `cargo xtask`

Every subcommand prints one line per finding to standard error and exits with 0 on success, 1 on findings and 2 on a
usage or environment error.

| Command | Options | Effect |
| --- | --- | --- |
| `cargo xtask fmt` | `--fix` | Format check (FR-006); `--fix` rewrites |
| `cargo xtask lint` | | Clippy, `shellcheck`, `rt lint` (FR-007) |
| `cargo xtask check-deps` | | Allow-list, licenses, origin rows, I/O isolation, npm references (FR-008) |
| `cargo xtask test` | `--target linux-x64\|linux-arm64`, `--musl`, `--reactor-backend io_uring\|epoll\|linux-aio`, `-- <cargo test options>` | Workspace and `std/` tests on the chosen target and reactor backend (FR-009, 002 FR-005) |
| `cargo xtask coverage` | `--min <n>`, `--unit <crate>` | Coverage per crate and module (FR-010) |
| `cargo xtask miri` | | Miri on modules without FFI (FR-012) |
| `cargo xtask strict-suite` | | Strict-mode programs and their diagnostics (FR-020) |
| `cargo xtask differential` | | Differential tests (FR-020) |
| `cargo xtask bench-reference` | | Reference benchmark scenario (FR-020) |
| `cargo xtask tsc-agree` | `--select`, `--case <name>` | Agreement of rt's type checker with the pinned official compiler on the rt corpus and the selected conformance tests; `--select` rewrites the selection (007 FR-010, FR-011) |
| `cargo xtask specs` | | Specification checks (FR-021) |
| `cargo xtask origin` | `--write`, `--check`, `--tree-hash <folder>` | Generated tables of `docs/origin.md`; the SHA-256 of a folder row (FR-017) |
| `cargo xtask check-workflows` | | `actionlint` and SHA pinning (FR-016) |
| `cargo xtask check-rtx` | | Pages, stabilizations and announced removals of the experimental modules (040 FR-013 to FR-015) |
| `cargo xtask ci` | `--quick` | Every gate in order (FR-011) |

### `cargo xtask fuzz`

```ts
cargo xtask fuzz <target> [--time <s>] [--all] [--minimize]
```

Coverage-guided fuzzing of one target or all, with corpora and regression tests.
