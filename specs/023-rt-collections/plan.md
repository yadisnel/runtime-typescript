# Implementation plan: 023 `rt:collections`

**Branch**: `023-rt-collections` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

Write each structure in strict TypeScript over a small set of intrinsics (`memcpy`, `hashBytes`, `probe`) in `rt-abi`.

## Technical context

- Language: rt TypeScript.
- Testing: property tests with reference models.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
std/collections/{mod.ts, vec.ts, hashmap.ts, hashset.ts, deque.ts, heap.ts, btree.ts, bitset.ts, hash.ts, tests/}
```

## Performance budget

SC-002; `Vec.push` amortized under 2 ns.

## Complexity tracking

None.
