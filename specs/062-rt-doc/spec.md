# Specification 062: `rt doc`

**Branch**: `062-rt-doc` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M5 · **Source**: agent-development review of 11-12-2026 (D-055); design document sections 6.1 (`rt doc`) and 11.4.

## Summary

`rt doc` generates the documentation of a project's public API from its types and TSDoc comments, as static HTML pages
or JSON, with examples that are compiled and run as tests. The registry uses it for every published version, and the
standard library's reference is generated the same way. It also writes an OpenAPI 3.1 document of the application's
routes and server functions from their types.

## User stories

### Story 1: documentation from types (P1)

As a library author, I want `rt doc` to produce browsable docs with working examples.

Independent test: run on `std/` and on a fixture package; every export has a page entry; examples run.

### Story 2: an OpenAPI document (P2)

As an API developer, I want an OpenAPI document generated from my routes.

Independent test: the `rest-api` example's document validates against the OpenAPI 3.1 schema.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-rt-doc.md` exists with its behaviour.
- **FR-002**: Every exported symbol gets an entry with its declared signature, its comment and links to the types it mentions; undocumented exports are listed with a warning.
- **FR-003**: `@example` blocks compile and run with `rt test --doc`; a failing example fails the test run.
- **FR-004**: HTML output is static, searchable with a prebuilt index, readable without JavaScript, and follows the interface rules of `CLAUDE.md`.
- **FR-005**: `--openapi` produces an OpenAPI 3.1 document with paths from file routes and server functions, schemas from 048 and examples from doc comments.
- **FR-006**: Comments follow the prose rules; `rt lint` reports doc comments with prose signs as `lint::doc-prose` (a warning, like every rule always on, 063
  FR-004).
- **FR-007**: `rt doc --llms` writes `llms.txt` (an index with one line per module and a short description, following the llms.txt proposal) and `llms-full.txt` (every public symbol with its signature, one-paragraph behaviour and one example), for the standard library in the toolchain and for any project or package; the registry serves both files for every published package.
- **FR-008**: The standard library documentation is published at a stable public URL with each toolchain release and submitted to Context7 so coding agents can look it up; the submission is a publishing action done with the owner's authorization.

### Success criteria

- **SC-001**: `rt doc` on `std/` documents every public symbol of the contracts of this repository.
- **SC-002**: Generated OpenAPI documents validate.
- **SC-003**: Documentation of `std/` generated in under 10 s.
- **SC-004**: `llms-full.txt` of the standard library contains every symbol of the API contracts of this repository with a compiling example, checked by `rt test --doc`.

## Edge cases

- A re-exported symbol: documented once at its origin with a link from the re-export.
- A comment with an unknown tag: kept as text with a warning.
