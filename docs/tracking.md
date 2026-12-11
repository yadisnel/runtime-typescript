# Code tracking

Each work cycle adds a section with its date. The section lists the tasks closed with their specification and task ids,
the tests added with their result, the coverage measured per crate and per `std/` module, and each defect found with
its fix. Sections are ordered from the newest cycle to the oldest.

## 11-12-2026: 001 foundation and the engine copy of 002

| Item | Result |
| --- | --- |
| Closed tasks | 001 T001 to T007, T009 to T015, T020 to T023, T025 and T026; 002 T001 |
| Tests | 72 of `xtask`, some of them running the real Clippy, rustfmt, shellcheck, Miri, libFuzzer, llvm-cov and specification scripts; 5 of `rt-names`; all green on macOS |
| Gates | `cargo xtask ci --quick` passes |

| Coverage | `xtask` 99.2 % lines, 100 % functions, 99.7 % branches; `rt-names` 100 % (`cargo xtask coverage --min 95`) |

### Defects found and fixed in the cycle

- 001 specification: Miri and branch coverage exist only on nightly (FR-010, FR-012); the suite gates could not pass
  before their owners existed (FR-020); the image of FR-014 listed LLVM, which 052 builds; Debian trixie ships Python
  3.13, not 3.12; `rustc` 1.98.0 reports LLVM 22.1.8 (D-052).
- `cargo xtask import` renamed any `[package]` line starting with `name`, such as `namespace`.
- `llvm-cov` counts each compiled copy of a function and a branch; coverage merges them by source position.
- The engine copy did not compile on macOS where its crate documentation sat below a `cfg` (D-056).
- Engine (fix log of `docs/origin.md`): dropping a chain of deleters recursed once per link and, without
  optimization, overflowed an engine thread stack with no guard page, corrupting the heap. TeselaDB has the same
  defect, hidden by its `opt-level = 1`.
