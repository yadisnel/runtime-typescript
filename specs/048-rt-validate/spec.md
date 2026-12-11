# Specification 048: `rt:validate`

**Branch**: `048-rt-validate` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 (the locale hook of FR-005 is wired when 049 lands in M3) · **Source**: the `rt:validate` row of section 12.1 (validators generated from types with localizable messages), section 9.3 and 13.3.

## Summary

`rt:validate` generates validators from TypeScript types. A route parameter, a query string, a request body, a server
function input, a configuration file and a JSON document all go through the same generated code, which reports every
problem with its path, a stable code and a message that `rt:i18n` can translate. Constraints the type system cannot
express (ranges, lengths, patterns, formats) are written as refinement brands on the type, so the type stays the single
source of truth. The same types produce JSON Schema for API documentation.

## User stories

### Story 1: one type, every check (P1)

As an API developer, I want `{ email: Email; age: i32 & Min<18> }` to validate requests without writing a schema.

Independent test: the validation corpus of every refinement and format.

Acceptance scenarios:

1. Given `{ "email": "x", "age": 12 }`, when validated, then the issues are `$.email: format email` and `$.age: min 18`.

### Story 2: messages in the user's language (P2)

As a developer of a Spanish site, I want validation messages in Spanish.

Independent test: the same input with the `es` locale active.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-validate.md` exists with its behaviour.
- **FR-002**: Validators are generated per type at compile time and shared by every use; they never allocate on success.
- **FR-003**: Refinement brands are optional brand properties for the official compiler, so refined types stay valid TypeScript (principle I), and checks for rt.
- **FR-004**: Every issue has a JSON-pointer path, a code from the contract's issue list, parameters and a message; validation reports up to 100 issues.
- **FR-005**: Messages default to English and Spanish and are overridable per locale; with `rt:i18n` they follow the active locale.
- **FR-006**: `jsonSchema<T>()` produces JSON Schema 2020-12 at compile time.
- **FR-007**: `is<T>` narrows `unknown` and `JsonValue` (003 FR-015).

### Success criteria

- **SC-001**: Every symbol has tests; the corpus covers every refinement, format and nesting.
- **SC-002**: Validating a 20-field object with no errors under 100 ns.
- **SC-003**: Generated JSON Schemas validate the same corpus identically under a reference JSON Schema validator.

## Edge cases

- A recursive type: validated with a depth limit of 64.
- A refinement on a union member: applied only when that member matches.
