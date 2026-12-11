# Tasks: 055 `rt:test`, `rt test` and `rt bench`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `testServer` tests on `examples/rest-api`; fail first (FR-005)
- [ ] T002 [US2] `std/test/tests/clock.test.ts`: clock and timer mock tests; fail first (FR-004)
- [ ] T003 [US3] `crates/rt-cli/tests/bench.rs`: benchmark comparison fixture with a deliberate slowdown; fail first (FR-009)

## Phase 2: the module and commands
- [ ] T004 [US1] `std/test/`, `crates/rt-cli/src/cmd/test.rs` and `bench.rs`: `test`, `describe`, `beforeAll`, `afterAll`, `beforeEach`, `afterEach`, `expect`, `Expectation.prototype.toEqual`, `Expectation.prototype.toThrowCode`, `Expectation.prototype.toMatchSnapshot`, `TestContext.prototype.skip`, `mockClock`, `mockFetch`, `mockFn` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006, FR-009)
- [ ] T005 [US1] `std/test/`, `crates/rt-cli/src/cmd/test.rs` and `bench.rs`: `testServer`, `TestServer.prototype.fetch`, `TestServer.prototype.close`, `bench`, `rt test`, `rt bench` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006, FR-009)
- [ ] T006 `crates/rt-cli/src/cmd/test.rs`: parallel runner across cores and deterministic seeds (FR-002, FR-006)
- [ ] T007 `std/test/expect.ts`: typed diffs and snapshots (FR-003)
- [ ] T008 TypeScript coverage through `.rt_lines` (FR-007)
- [ ] T009 `ERR_TEST_SKIP` behaviour and the absence of skip, only and todo (FR-008)

## Browser tests for applications

- [ ] T010 [US4] `std/test/browser/tests/`: sign-up flow tests in Chromium and Firefox; fail first (FR-011, FR-012)
- [ ] T011 `std/test/browser/tests/a11y/`: accessibility rule fixtures; fail first (FR-014, SC-006)
- [ ] T012 [US4] `std/test/browser/` and `crates/rt-std-browser`: `browser`, `Browser.prototype.page`, `Page.prototype.goto`, `Page.prototype.getByRole`, `Page.prototype.getByLabel`, `Page.prototype.getByText`, `Page.prototype.getByTestId`, `Locator.prototype.click`, `Locator.prototype.fill`, `Locator.prototype.expect`, `Page.prototype.screenshot`, `Page.prototype.expectScreenshot`, `Page.prototype.accessibility`, `Page.prototype.trace` (FR-010, FR-011, FR-012, FR-013, FR-014, FR-015)
- [ ] T013 `crates/rt-std-browser/src/diff.rs`: visual diff and update mode (FR-013)
- [ ] T014 `crates/rt-std-browser/src/trace.rs`: traces on failure (FR-015)
- [ ] T015 suite time on `examples/fullstack`, and every browser symbol tested in Chromium and Firefox (SC-004, SC-005)
## Phase 3: closing
- [ ] T016 `docs/tracking.md`: runner speed and coverage accuracy measurements (SC-002, SC-003)
- [ ] T017 coverage of `std/test/` at 95 % (SC-001)

