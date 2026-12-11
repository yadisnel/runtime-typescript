# Tasks: 056 Secure defaults

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `e2e/security/` attack corpus against a default `fullstack` project; fail first (FR-002, SC-001)
- [ ] T002 [US2] `e2e/security/`: warning tests for each disabled protection; fail first (FR-004, SC-002)

## Phase 2: the defaults
- [ ] T003 [US1] `crates/rt-cli/src/cmd/check_security.rs` and `std/http/server/security.ts`: `security defaults`, `rt check --security` (FR-001, FR-004)
- [ ] T004 `e2e/security/`: default CSP with per-request nonces in the renderer, and hash-based policies for prerendered pages, with a browser test that both load without CSP violations (FR-003)
- [ ] T005 `std/http/server/security.ts`: open redirect, header injection and smuggling checks in 033 (FR-002)
- [ ] T006 `crates/rt-std-net/src/tls.rs`: insecure TLS refusal in release builds (FR-005)
- [ ] T007 M5, once 059 exists: `crates/rt-cli/src/cmd/check_security.rs`: audit and install-script checks wired with 059 (FR-006)

## Security review (D-054)

- [ ] T008 `docs/security/threat-model.md`, the `threat model`, with every component, threat and mitigating requirement (FR-007, SC-004)
- [ ] T009 `SECURITY.md`, advisory publication to GitHub and to the registry feed, full-cycle test with a test advisory (FR-008, SC-004)
- [ ] T010 M5, once 063 exists: ReDoS corpus; then the step limit `regex.max_steps` in `crates/rt-regex` and the `lint::regex-redos` rule of 063 (FR-009, SC-005)
- [ ] T011 native dependency listing and `[security] native` policy with `ffi::native-denied` (FR-010, SC-006)
- [ ] T012 external audit: scope document, independent auditor, findings tracked to closure in `docs/audits/`, release gate in `cargo xtask release` (FR-011)
- [ ] T013 `nosniff`, attachment disposition and sandbox CSP for storage and uploads (FR-012)
## Phase 3: closing
- [ ] T014 `docs/tracking.md`: Mozilla Observatory scan of the example (SC-003)
- [ ] T015 coverage of `crates/rt-cli/src/cmd/check_security.rs` and `std/http/server/security.ts` at 95 % of lines, functions and branches (SC-001)
