# Tasks: 057 Performance

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: harness
- [ ] T001 `bench/run.sh` and `bench/lib/`: pinning, warm-up, rounds, machine description, JSON output (FR-003, FR-004)
- [ ] T002 `bench/apps/{rt, node, bun, axum, reqwest}/`: the same endpoints and schema; the Rust apps excluded from the workspace with their own lock files, and a test that `cargo xtask check-deps` passes with them present (FR-002)

## Phase 2: scenarios
- [ ] T003 [US1] `bench/`: `bench/run.sh`, `scenario plaintext`, `scenario json`, `scenario db`, `scenario latency`, `scenario startup`, `scenario size`, `scenario slow-clients`, `scenario dev-cycle`, `scenario reference` (FR-001, FR-003, FR-005)

## Phase 3: closing
- [ ] T004 [US1] `docs/tracking.md`: results for every scenario on both architectures and the generated table (FR-004, FR-006, SC-001, SC-003)
- [ ] T005 [US2] the `reference` gate wired into `cargo xtask bench-reference` with its baseline and the slowdown test (FR-005, SC-002)
- [ ] T006 coverage of `bench/lib/` at 95 % of lines, functions and branches (SC-001)
