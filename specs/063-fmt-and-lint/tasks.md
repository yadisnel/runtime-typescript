# Tasks: 063 `rt fmt` and `rt lint`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `crates/rt-fmt/tests/`: idempotence and AST-preservation tests over the corpus; fail first (FR-002, SC-001)
- [ ] T002 [US2] `crates/rt-lint/tests/`: lint corpus with a failing and a passing program per rule; fail first (FR-003, SC-002)

## Phase 2: the tools
- [ ] T003 [US1] `crates/rt-fmt` and `crates/rt-lint`: `rt fmt`, `rt lint`, `lint::unused-variable`, `lint::unused-import`, `lint::unused-export`, `lint::unreachable`, `lint::floating-promise`, `lint::await-in-loop`, `lint::shadowing`, `lint::no-console`, `lint::unsafe-html`, `lint::csrf-off`, `lint::static-nonce`, `lint::metric-cardinality` (FR-001, FR-002, FR-003)
- [ ] T004 [US1] `crates/rt-fmt` and `crates/rt-lint`: `lint::blocking-call`, `lint::secret-literal`, `lint::sql-select-star`, `lint::eq-null`, `lint::number-for-index`, `lint::money-float`, `lint::catch-ignore`, `lint::todo-comment`, `lint::test-skip`, `lint::disable-comment`, `lint::doc-prose` (FR-001, FR-002, FR-003)
- [ ] T005 no-disable policy: `lint::disable-comment` reported for every silencing comment (FR-004)
- [ ] T006 gates wired in `cargo xtask fmt` and `lint` (FR-005)
- [ ] T007 `crates/rt-lsp/tests/on_save.rs`: format and lint on save through the language server, with a test on a 1,000-line file under 50 ms (FR-006)

## Additions from the modern-frameworks review (D-039)

- [ ] T008 fixtures of each `lint::a11y-*` rule, failing and fixed; fail first (FR-007, SC-004)
- [ ] T009 `crates/rt-lint/src/rules/a11y/`: `lint::a11y-img-alt`, `lint::a11y-label`, `lint::a11y-accessible-name`, `lint::a11y-click-events`, `lint::a11y-aria-valid`, `lint::a11y-heading-order`, `lint::a11y-tabindex-positive`, `lint::a11y-autofocus`, `lint::a11y-media-captions`, `lint::a11y-html-lang` (FR-007)
- [ ] T010 `lint::seo-title-length`, `lint::sql-unchecked`, `lint::unauthorized-action`, `lint::draft-mode-unprotected` with their fixtures (FR-008)
## Security review (D-054)

- [ ] T011 `lint::regex-redos` with the ReDoS corpus of 056 as fixtures (FR-008)
## Phase 3: closing
- [ ] T012 lint speed on `examples/modules-200` (SC-003)
- [ ] T013 coverage of `rt-fmt` and `rt-lint` at 95 % (SC-001)

