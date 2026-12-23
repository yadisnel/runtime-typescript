# Implementation plan: 011 Memory, collector and arenas

**Branch**: `011-memory-gc-arenas` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

M0: arenas and a heap that never collects (enough for the prototype of 014, which allocates almost only in arenas).
M1: the mark-sweep collector with conservative stack roots, incremental marking and lazy sweeping, finalizers, the
verifier and the stress mode. M4: generations with sticky mark bits and card marking, measured against M1 with the
benchmarks of 057. Everything lives in `crates/rt-gc`, on top of the engine's per-core allocator.

## Technical context

- Language: Rust with `unsafe` (`rt-gc` is in the constitution's list), Miri on the size-class and arena logic.
- Testing: unit tests per allocator piece, a heap model checked against random operation sequences (property tests),
  the full suite under stress and verify, pause benchmarks.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Precise heap tracing needs fixed shapes |
| II. One core | Complies | Heap and arenas per core, no synchronization |
| III. One compiler | Complies | Same pointer maps from both back ends |
| IV. Linux | Complies | |
| V. Batteries | n/a | |
| VI. Secure | Complies | Verifier and arena checks |
| VII. Verification first | Complies | Model tests first |
| VIII. Performance | Complies | SC-001, SC-002, SC-004 |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies | Both collectors specified, with milestones |

## Structure

```text
crates/rt-gc/src/{lib.rs, header.rs, object.rs, core_ctx.rs, core_tls.rs, params.rs, memory.rs, chunk_map.rs,
                  size_class.rs, run.rs, space.rs, large.rs, type_info.rs, heap.rs, collect.rs, mark.rs, roots.rs,
                  conservative.rs, cards.rs, generations.rs, arena.rs, pool.rs, finalize.rs, weak.rs, verify.rs, oom.rs, stats.rs}
crates/rt-gc/tests/{model.rs, arena.rs, allocator.rs, collect.rs, finalize.rs, generations.rs, weak.rs}
```

## Performance budget

SC-001, SC-002, SC-004.

## Complexity tracking

| Item | Why it is needed | Simpler alternative rejected because |
| --- | --- | --- |
| Conservative stack scanning | Stack maps from two back ends at every safepoint cost compile time and code size | Precise stack maps would have to agree in every build mode at every safepoint |
