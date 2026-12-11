# Tasks: 029 `rt:result`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/result/tests/`: every method, layout checks; fail first (FR-001, FR-002)

## Phase 2: the module
- [ ] T002 [US1] `std/result/mod.ts`: `Result`, `ok`, `err`, `Result.prototype.isOk`, `Result.prototype.isErr`, `Result.prototype.map`, `Result.prototype.mapErr`, `Result.prototype.andThen`, `Result.prototype.orElse`, `Result.prototype.unwrap`, `Result.prototype.unwrapOr`, `Result.prototype.unwrapOrElse`, `Result.prototype.expect`, `Result.prototype.match` (FR-001, FR-002, FR-003)
- [ ] T003 [US1] `std/result/mod.ts`: `Result.prototype.toOption`, `Result.try`, `Result.fromPromise`, `Result.all`, `Option`, `some`, `none`, `Option.prototype.isSome`, `Option.prototype.isNone`, `Option.prototype.map`, `Option.prototype.andThen`, `Option.prototype.filter`, `Option.prototype.unwrap`, `Option.prototype.unwrapOr` (FR-001, FR-002, FR-003)
- [ ] T004 [US1] `std/result/mod.ts`: `Option.prototype.okOr`, `Option.prototype.toNullable`, `Option.from` (FR-001, FR-002, FR-003)
- [ ] T005 inlining and `match` lowering check on generated code (FR-003)
- [ ] T006 `ERR_UNWRAP` registered in 005 (FR-004)

## Phase 3: closing
- [ ] T007 `docs/tracking.md`: benchmark against exceptions (SC-002)
- [ ] T008 `docs/tracking.md`: coverage at 95 % (SC-001)
