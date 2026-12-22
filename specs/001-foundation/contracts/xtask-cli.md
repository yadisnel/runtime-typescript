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
| `cargo xtask test262` | `--release`, `--filter <text>`, `--select` | The tests of test262 that 019 selects, and their selection (019 FR-002) |
| `cargo xtask strict-suite` | `--suite strict\|lang` | Strict-mode programs and their diagnostics (FR-020), or the programs of the notes of rt in the contracts of 019 |
| `cargo xtask differential` | | Differential tests (FR-020) |
| `cargo xtask bench-reference` | | Reference benchmark scenario (FR-020) |
| `cargo xtask tsc-agree` | `--select`, `--case <name>` | Agreement of rt's type checker with the pinned official compiler on the rt corpus and the selected conformance tests; `--select` rewrites the selection (007 FR-010, FR-011) |
| `cargo xtask specs` | | Specification checks (FR-021) |
| `cargo xtask origin` | `--write`, `--check`, `--tree-hash <folder>` | Generated tables of `docs/origin.md`; the SHA-256 of a folder row (FR-017) |
| `cargo xtask roots` | `--check`, `<csv>` | Writes the table of `rt-roots` from the stored CCADB report, or from a new one whose SHA-256 is pinned; `--check` compares (032 FR-004, D-069) |
| `cargo xtask check-workflows` | | `actionlint` and SHA pinning (FR-016) |
| `cargo xtask check-rtx` | | Pages, stabilizations and announced removals of the experimental modules (040 FR-013 to FR-015) |
| `cargo xtask api-diff` | `[<tag>]` | The exports of `rt:*` against the last release, and the version they ask for (040 FR-016) |
| `cargo xtask vsix` | | Packs `editors/vscode` in `target/vsix/rt-<version>.vsix`, without npm (064 FR-005) |
| `cargo xtask ci` | `--quick` | Every gate in order (FR-011) |

### `cargo xtask api-diff`

```ts
cargo xtask api-diff [<tag>]
```

Checks the `std` of the tag, by default the last release, and the one of the working tree, and compares the exports of
their `rt:*` modules with the members of the types they lead to. The version of `Cargo.toml` must be at least the one
that the changes ask for:

| Change | From 1.0 | Before 1.0 |
| --- | --- | --- |
| A new module or export, an optional member, a member of a class, more optional parameters, a member no longer readonly | minor | patch |
| Any other difference in a type, and an export that is gone | major | minor |

From 1.0, an export that is gone must have `@deprecated` in the comment of its declaration in the release compared.

### `cargo xtask fuzz`

```ts
cargo xtask fuzz <target> [--time <s>] [--all] [--minimize]
```

Coverage-guided fuzzing of one target or all, with corpora and regression tests.
