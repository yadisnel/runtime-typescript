# Specification 055: `rt:test`, `rt test` and `rt bench`

**Branch**: `055-rt-test-and-bench` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: design document section 13.2, the `rt:test` row of 12.1 and section 6.1 (`rt test`, `rt bench`); review against modern frameworks (D-039); Playwright and Cypress as the standard of web application testing; design document section 13.2.

## Summary

Tests in rt are compiled like production code, so what passes in a test is what is deployed. `rt:test` has the test
and benchmark API: tests and suites with hooks, typed expectations with diffs and snapshots, a controllable clock,
mocks for functions and `fetch`, and an in-process server that runs the application's real router without opening
ports. `rt test` runs test files in parallel across cores with deterministic seeds and measures coverage of TypeScript
code. `rt bench` runs benchmarks with statistics and compares them with the previous run.


`rt:test` tests routes in process (055), and the repository's own system tests drive browsers (065), but applications
built with rt had no way to write browser tests. Modern stacks ship that as standard practice. This specification
exposes the browser driver of 065 to applications as `rt:test/browser`, with role-based locators, auto-waiting
assertions, screenshots with visual comparison, accessibility checks and traces, running against the in-process server
without npm.

## User stories

### Story 1: integration tests without ports (P1)

As a developer, I want to test my routes through the real router and middleware in process.

Independent test: a test of `examples/rest-api` with `testServer` calling every route.

Acceptance scenarios:

1. Given `const s = await testServer()`, when `await s.fetch("/api/health")`, then the response is the route's, and no socket was opened.

### Story 2: deterministic time (P1)

As a developer, I want to test code with timeouts without waiting.

Independent test: a test with `mockClock` advancing 10 minutes in a millisecond.

### Story 3: benchmarks that tell me if I made it slower (P2)

As a developer, I want `rt bench` to compare with the last run and say whether the change is significant.

Independent test: two runs with a deliberate 20 % slowdown report it as significant.

### Story 4: test the real page (P1)

As a developer, I want to test the sign-up flow in Chromium and Firefox from `rt test`.

Independent test: the `fullstack` sign-up flow test passes in both engines, with JavaScript on and off.

Acceptance scenarios:

1. Given `await page.getByRole("button", { name: "Sign up" }).click()`, when the form is invalid, then `page.getByText("Enter a valid email address").expect().toBeVisible()` passes.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-test.md` exists with its behaviour.
- **FR-002**: Test files compile with the same pipeline as production (development build by default, `--release` for LLVM) and run in parallel across cores, one file per core at a time.
- **FR-003**: `expect` matchers are typed: `toEqual` takes the static type of the value and prints a structural diff on failure.
- **FR-004**: `mockClock` replaces the clock and timers of the current test only; `mockFetch` intercepts outgoing HTTP of the test.
- **FR-005**: `testServer` runs the application's router, middleware and server functions in process with an in-memory transport; `database: "memory"` uses SQLite in memory for `rt:sql`, `"docker"` starts the project's database image.
- **FR-006**: `--seed` makes `Math.random`, hash seeds, test order and generated IDs deterministic; the seed of every run is printed.
- **FR-007**: Coverage covers TypeScript lines, functions and branches through `.rt_lines` mapping, written as LCOV and HTML.
- **FR-008**: `skip`, `only` and `todo` do not exist as ways to omit tests (common rules); `TestContext.skip` fails the test with `ERR_TEST_SKIP`.
- **FR-009**: `rt bench` runs in release builds on pinned cores with warm-up, reports statistics and compares with a stored run using Welch's t-test at 95 %.
- **FR-010**: Every symbol of `contracts/api-browser.md` exists with its behaviour.
- **FR-011**: The driver uses the Chrome DevTools Protocol with Chromium and WebDriver BiDi with Firefox, with browsers from the pinned test image; no npm.
- **FR-012**: Locators resolve by the accessibility tree; actions wait for actionability; assertions retry until their timeout (default 5 s).
- **FR-013**: Visual comparisons use a perceptual diff with a configurable ratio; updated with `rt test -u`.
- **FR-014**: Accessibility checks implement the WCAG 2.2 A and AA rules of the contract's list and report each violation with its element and rule.
- **FR-015**: On failure the trace, a screenshot and the console are saved and their paths printed.

### Success criteria

- **SC-001**: Every symbol has tests; `rt test` runs the standard library's own suites.
- **SC-002**: A suite of 1,000 small tests runs in under 2 s on 8 cores after compilation.
- **SC-003**: Coverage percentages match a manual count on a fixture project.
- **SC-004**: Every symbol has tests in both engines.
- **SC-005**: The `fullstack` browser suite runs in under 60 s.
- **SC-006**: The accessibility rules flag the fixtures of each rule and pass the fixed versions.

## Edge cases

- A test that leaves a timer running: reported as a leak with its creation stack.
- A test that never resolves: fails at its timeout (default 5 s) with the pending awaits listed.
- A browser that crashes: the test fails with the browser's log.
- A test that leaves pages open: closed at the end of the test.
