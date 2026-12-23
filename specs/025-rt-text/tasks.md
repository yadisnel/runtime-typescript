# Tasks: 025 `rt:text`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [x] T001 [US1] `crates/rtc-tests/std/text/format.ts` with the specifier table and `crates/rt-cli/tests/text_templates.rs` with the programs of `text::format-args`; fail first (FR-002)
- [x] T002 [US2] `crates/rtc-tests/std/text/regex.ts` and `crates/rt-std-text/tests/regex.rs` with DFA and `regress` cases and typed groups; fail first (FR-003)
- [x] T003 Unicode conformance files fetched and run in `crates/rt-cldrgen/tests/ucd.rs`, and `crates/rtc-tests/std/text/` for the case, slug, wrap, HTML, distance and template functions with boundary cases; fail first (FR-004, FR-005, FR-006)

## Phase 2: the module
- [x] T004 [US1] `std/text/`: `format`, `formatTo`, `StringBuilder`, `StringBuilder.prototype.append`, `StringBuilder.prototype.appendLine`, `StringBuilder.prototype.appendChar`, `StringBuilder.prototype.length`, `StringBuilder.prototype.byteLength`, `StringBuilder.prototype.clear`, `StringBuilder.prototype.toString`, `re`, `Regex`, `Regex.compile`, `Regex.prototype.test` (FR-001, FR-002, FR-003)
- [x] T005 [US1] `std/text/`: `Regex.prototype.find`, `Regex.prototype.findAll`, `Regex.prototype.captures`, `Regex.prototype.replace`, `Regex.prototype.replaceAll`, `Regex.prototype.split`, `Regex.prototype.source`, `Regex.prototype.flags`, `graphemes`, `graphemeCount`, `codePoints`, `words`, `displayWidth`, `normalize` (FR-001, FR-003, FR-004)
- [x] T006 [US1] `std/text/`: `isNormalized`, `caseFold`, `equalsIgnoreCase`, `slugify`, `camelCase`, `pascalCase`, `snakeCase`, `kebabCase`, `titleCase`, `shorten`, `wrap`, `dedent`, `indent`, `escapeHtml` (FR-001, FR-004, FR-005)
- [x] T007 [US1] `std/text/`: `unescapeHtml`, `levenshtein`, `similarity`, `Template`, `Template.compile`, `Template.prototype.render`, `Template.prototype.renderTo` (FR-001, FR-005, FR-006)
- [x] T008 `crates/rt-std-text/src/format.rs` and `crates/rt-project/src/text_format.rs`: the check of literal templates; `crates/rtc-lower/src/text_format.rs`: their code, without the template at run time (FR-002)
- [x] T009 `crates/rt-std-text/src/dfa.rs`: build-time DFA compilation (FR-003)
- [x] T010 `crates/rt-std-text/src/template.rs` and `crates/rt-project/src/text_template.rs`: template checks (FR-006)

## Phase 3: closing
- [ ] T011 regex throughput and `format` benchmarks (SC-002, SC-003)
- [ ] T012 coverage of `std/text/` and `rt-std-text` at 95 % (SC-001)
