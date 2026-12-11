# CLAUDE.md — specs/

The root `CLAUDE.md` applies here in full. This folder holds the Spec Kit specifications of rt, one folder per
specification, in the order of the root `README.md`.

- A specification is written before its code. A defect against a specification is fixed in the code; a change of
  behaviour is first written in `spec.md`, then in `plan.md`, the contracts and `tasks.md`, in the same change.
- `spec.md` starts with `**Branch**`, `**Date**`, `**Status**` (`specified`, `planned`, `in progress` or `closed`) and
  `**Source**` (the sections of the design document or the decisions it comes from).
- Requirements `- **FR-NNN**: …`, success criteria `- **SC-NNN**: …`, numbered without gaps. Tasks
  `- [ ] TNNN [P] [USn] <path>: <what> (FR-NNN, SC-NNN)`, numbered without gaps; tests before implementation.
- API contracts are `contracts/api-<module>.md`. Each public symbol is a level-3 heading `` ### `name` `` followed by its
  TypeScript or Rust signature in a fenced block and its behaviour: parameters, result, errors with their `code`, edge
  cases and complexity. Every symbol is named by a task; `scripts/check-api.sh` checks it.
- Paths in tasks are paths of this repository (`crates/…`, `std/…`, `registry/…`, `e2e/…`, `bench/…`).
- `plan.md` has "Technical context", "Constitution check" (one row per principle), "Structure", "Performance budget"
  and "Complexity tracking".
- Before closing a change here: `scripts/check-traceability.sh`, `scripts/check-api.sh` and `scripts/check-prose.sh`
  end in `OK`. The Spec Kit skills live in `.claude/skills/` at the root (`speckit-specify`, `speckit-plan`,
  `speckit-tasks`, `speckit-analyze`, `speckit-implement`).
