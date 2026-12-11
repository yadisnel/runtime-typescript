# Specification 063: `rt fmt` and `rt lint`

**Branch**: `063-fmt-and-lint` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M5 · **Source**: eslint-plugin-jsx-a11y and Next.js lint defaults (review D-039); design document section 6.1 (`rt fmt`, `rt lint`: integrated, without configuration); decisions D-032.

## Summary

`rt fmt` formats TypeScript and TSX with one style and no configuration, so every rt project looks the same. `rt lint`
checks the typed program for mistakes the type system does not catch and for rt-specific risks: floating promises,
unused code, blocking calls on a core, unescaped HTML, disabled CSRF, constant nonces, money in floats, swallowed errors
and deferred-work comments. The rules have fixed severities; a finding is fixed at its cause, never silenced
(common rules), so there is no comment to disable a rule.

## User stories

### Story 1: one style everywhere (P1)

As a developer, I want `rt fmt` to format any valid file the same way every time.

Independent test: format the standard library, the examples and the TypeScript conformance corpus twice; the second pass changes nothing and the official compiler still accepts every file.

### Story 2: mistakes caught before running (P1)

As a developer, I want `rt lint` to find a forgotten `await`.

Independent test: the lint corpus: one failing and one passing program per rule.

Acceptance scenarios:

1. Given `db.sql\`delete from t\`` without `await`, then `lint::floating-promise` is reported with the `await` fix.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-fmt-lint.md` exists with its behaviour.
- **FR-002**: The formatter prints from the SWC AST with comments preserved, the style of D-032, and a line-fitting algorithm (Wadler-style pretty printing) for the 100-column limit; output is idempotent and semantically identical (same AST after formatting).
- **FR-003**: Lint rules run on the typed IR of 007 and use the same diagnostic engine as the compiler (016), with `rt fix` fixes where a rule has one.
- **FR-004**: There is no inline or file-level way to disable a rule; a rule's severity is fixed; `--deny-warnings` turns warnings into errors.
- **FR-005**: `rt fmt --check` and `rt lint` are gates of this repository for `std/`, `registry/` and `examples/` (001 FR-006, FR-007).
- **FR-006**: Both run on save through the language server (064) in under 50 ms for a 1,000-line file.
- **FR-007**: The accessibility rules of JSX check, at compile time, what the HTML of a component will contain: images without `alt`, form controls without a label, buttons and links without accessible names, `onClick` on non-interactive elements without a role and keyboard handler, invalid ARIA attributes and roles, heading levels that skip, positive `tabIndex`, `autoFocus`, media without captions, and `lang` missing on the root layout; they are the `lint::a11y-*` rules of the contract.
- **FR-008**: The rules named by other specifications exist here with their severity: `lint::seo-title-length` (068), `lint::sql-unchecked` (036), `lint::unauthorized-action` (047), `lint::draft-mode-unprotected` (066), `lint::regex-redos` (056).

### Success criteria

- **SC-001**: Formatting is idempotent and AST-preserving on the whole corpus.
- **SC-002**: Every rule has a failing and a passing program in the lint corpus.
- **SC-003**: `rt lint` of `examples/modules-200` under 300 ms.
- **SC-004**: Every `lint::a11y-*` rule flags its failing fixture and passes its fixed fixture, and the `fullstack` example has no finding.

## Edge cases

- A file with syntax errors: `rt fmt` leaves it unchanged and reports the errors.
- Very long string literals: never split; the line may exceed 100 columns.
