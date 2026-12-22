# Research: 008 Analysis

## R1. Escape analysis

- Decision: interprocedural, flow-insensitive points-to with per-function summaries (connection graphs in the style of
  Choi et al., "Escape analysis for Java", OOPSLA 1999), specialized to three regions: stack, arena, heap.
- Reason: a request handler calls many small functions; intraprocedural analysis would send most values to the heap.
- A flow of a value makes what both ends hold one node, so the graph stays linear in the size of the function. What an
  object holds is one node, whatever the field: a value stored in one field and read from another counts as the same.

## R2. Merging identical instantiations

- Decision: merge instantiations whose lowered IR is identical after replacing pointer types by a generic pointer.
- Reason: limits code growth from generics over reference types, which all share one representation.
- The pass decides it on the typed IR, before the lowering: two instantiations of a function are one when their
  arguments are held the same way, the function only moves the values of those types, and it calls merged
  instantiations. A test, an operator, a conversion or a member of a value counts as a look into it, and so does every
  call of native code outside a list of the array members that move elements.

## R3. Determinism

- Decision: every table is ordered by node id; no hash map iteration order reaches the output.
- Reason: reproducible builds (FR-013) and stable caches (018).
