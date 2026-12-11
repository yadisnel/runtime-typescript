# Research: 007 Type checker

## R1. Why an own checker

- Decision: an own checker of the subset (design document, risk of 15.1).
- Reason: the compiler needs concrete types for every expression after generic resolution, which the official
  compiler does not expose without its JavaScript API, and the toolchain cannot depend on Node.

## R2. Conformance corpus

- Decision: the `tests/cases/conformance` and `tests/cases/compiler` folders of the official TypeScript repository, at
  the commit of the pinned version, filtered to the subset (FR-011), used as test data under their Apache-2.0 license.
- Reason: they encode decades of edge cases; agreement on them is the measurable form of principle I.

## R3. Interface summaries

- Decision: each module exports a summary (exported symbols and their types); importers depend on the summary's hash.
- Reason: makes incremental checking proportional to the change (FR-009).
