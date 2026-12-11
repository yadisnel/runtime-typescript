# Specification 065: System tests and examples

**Branch**: `065-e2e-and-examples` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 (hello), M2 (rest-api), M3 (fullstack) · **Source**: design document chapter 16 (exit criteria of each milestone) and section 13.2.

## Summary

The examples are the exit criteria of the milestones: `hello` for M0, `rest-api` for M2 and `fullstack` (login, CRUD and
real time without external dependencies) for M3, plus `modules-200` and `techempower` for the measurements of 057. The
system suites drive the real `rt` and the real executables from outside, on both targets, and check what a user
observes: exit codes, outputs, HTTP responses, browser behaviour, the life cycle of the process and the security
corpus. M4's exit criterion, a real application deployed in production, is met by deploying `registry/` (061) with the
owner's authorization.

## User stories

### Story 1: milestones closed by running code (P1)

As the owner, I want each milestone closed only when its example works end to end on both targets.

Independent test: `e2e/run.sh --suite examples` on both targets.

Acceptance scenarios:

1. Given the M3 milestone, when its suite runs, then `examples/fullstack` passes login, CRUD, real-time and no-JavaScript form tests in Chromium and Firefox.

### Story 2: one command for every suite (P1)

As a developer, I want one command to run the system suites locally and in CI.

Independent test: `e2e/run.sh` on the owner's Mac through Docker and in the CI workflow.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-e2e.md` exists with its behaviour.
- **FR-002**: Each example is a normal rt project that passes `rt check`, `rt lint`, `rt test` and `rt build` in both modes on both targets, with no dependency outside `rt:*`.
- **FR-003**: `examples/fullstack` covers sign-up and login with sessions, CRUD with validation and server functions, a live list updated through a stream on several cores, islands, assets, i18n in `en` and `es`, emails to a test SMTP server, and works with JavaScript disabled for forms.
- **FR-004**: The suites run in the Linux image with the services they need, started by `e2e/compose.yaml` from the images of the contract `pinned-tools.md` of 001, on `linux-x64` and `linux-arm64`.
- **FR-005**: Each e2e test names the requirement it covers in a comment (`// covers 040/FR-012`), and `cargo xtask e2e-coverage` lists requirements of every specification without an e2e test where the specification's success criteria need one.
- **FR-006**: The M4 exit criterion is the production deployment of `registry/`, performed with the owner's authorization for that deployment.

### Success criteria

- **SC-001**: Every suite passes on both targets before the milestone it closes is declared done.
- **SC-002**: `e2e/run.sh` runs every suite in under 30 minutes on 16 cores.
- **SC-003**: `cargo xtask e2e-coverage` reports no missing system test for success criteria that require one.

## Edge cases

- A flaky browser test: diagnosed and fixed at its cause (common rules); retries are not added.
- A service container that fails to start: the suite fails with the container's logs.
