# Tasks: 070 Development with AI agents

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US2] `crates/rt-migrate/tests/`: sample applications of Next.js, Express and Remix with expected migration reports; fail first (FR-002, SC-002)
- [ ] T002 `crates/rt-cli/tests/skills.rs`: skill tests that run each skill's steps on a starting project; fail first (FR-003, SC-003)
- [ ] T003 [US1] `evals/tasks/`: the 40-task corpus with checks (FR-004)

## Phase 2: tools
- [ ] T004 [US1] `crates/rt-migrate`, `crates/rt-project/templates/skills/`, `evals/` and `crates/xtask/src/agent_eval.rs`: `rt migrate`, `agent skills`, `evaluation corpus`, `cargo xtask agent-eval`, `diagnostic improvement loop` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006)
- [ ] T005 `crates/xtask/src/agent_eval.rs`: agent-eval isolation and the owner authorization prompt before any hosted-model run (FR-005)
- [ ] T006 `crates/rt-migrate/src/next.rs`: release evaluation record and the 5-point rule (FR-006)

## Phase 3: closing
- [ ] T007 `evals/results/`: reference agent run on the corpus with the results recorded (SC-001)
- [ ] T008 coverage of `crates/rt-migrate` and `crates/xtask/src/agent_eval.rs` at 95 % of lines, functions and branches (SC-001)
