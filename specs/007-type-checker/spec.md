# Specification 007: Type checker

**Branch**: `007-type-checker` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: design
document sections 3.1, 4.1 (types) and 4.3, risk "maintaining an own type checker" of 15.1; decisions D-010, D-016.

## Summary

rt has its own type checker, written in Rust, limited to the subset of 003. It checks types the way the official
TypeScript compiler does for that subset, applies the strict-mode rules, and produces a typed high-level IR in which
every expression has a resolved type and every name a resolved symbol: the input of the analysis (008). It never
accepts a program the official compiler rejects. To keep that promise the checker is measured against the official
compiler on two corpora: rt's own and the conformance tests of the TypeScript repository filtered to the subset. The
checker grows by milestone (D-010) and, when this specification closes, covers the whole subset. It is fast enough to
run on every save through the language server (064).

## User stories

### Story 1: the same type errors as the official compiler (P1)

As a developer, I want rt to report a type error wherever the official compiler does, at the same position, so that the
editor and `rt check` never disagree.

Independent test: for every program of both corpora, the set of error positions of rt equals that of the official
compiler, for programs inside the subset.

Acceptance scenarios:

1. Given `const n: number = "x"`, when checked, then rt reports `type::not-assignable` at the initializer, where the
   official compiler reports TS2322.
2. Given a program inside the subset that the official compiler accepts, when checked by rt, then rt accepts it.

### Story 2: a typed IR for the rest of the compiler (P1)

As the analysis phase, I want every expression typed with a concrete type after generic resolution, so that shapes,
layouts and monomorphization need no further inference.

Independent test: dump the typed IR of the corpus and check that no expression has an unresolved type variable.

Acceptance scenarios:

1. Given `map(xs, x => x * 2)` with `xs: i32[]`, when checked, then the closure parameter has type `i32`, the literal
   `2` takes type `i32` and the call has type `i32[]`.

### Story 3: checking on save (P2)

As a developer in an editor, I want `rt check` and the language server to answer within the time of a keystroke on a
real project.

Independent test: in `examples/modules-200`, change one function body; the incremental check finishes under 50 ms.

## Requirements

### Functional requirements

- **FR-001**: The checker supports every type construct of `contracts/type-system.md` with the rules of the official
  compiler at the pinned version, for programs inside the subset.
- **FR-002**: The checker infers types of variables, returns, closures (contextual typing), generic arguments at calls
  (inference from arguments and from the expected type), literal widening and `const` contexts as the official compiler
  does.
- **FR-003**: Narrowing follows the control-flow analysis of the official compiler: `typeof`, `instanceof`, `in`,
  equality, truthiness, discriminants, type guards, assertion functions, `never` exhaustiveness, definite assignment.
- **FR-004**: Assignability is structural for object types and interfaces and follows the official compiler for
  classes (structural, with `private` and `#private` members making them nominal); excess property checks on object
  literals follow the official compiler.
- **FR-005**: Every type error has a code of the `type::` family mapped to the official error number in
  `contracts/type-codes.md`, the span the official compiler reports, and a message in plain English.
- **FR-006**: The checker applies every strict-mode rule of 003 after type checking, with its `strict::` code; a program
  with type errors gets its type errors first and strict-mode errors only for the parts that type-check.
- **FR-007**: The output is the typed IR of `contracts/typed-ir.md`: symbols, scopes, a type for every expression after
  generic resolution at the use site, resolved overloads, resolved property accesses with their declaring type, and
  the narrowed type at every reference.
- **FR-008**: Declaration files of the standard library (`std/**/*.d.ts` generated from `std/` sources) and of crates
  (060) are checked once per toolchain version and cached (018).
- **FR-009**: The checker works per module with interface summaries, so a change inside a function body rechecks only
  that module; a change of an exported signature rechecks its importers.
- **FR-010**: The differential check `cargo xtask tsc-agree` runs both checkers on the rt corpus and on the official
  conformance tests filtered to the subset, and fails when rt accepts a program the official compiler rejects, or when
  the error positions differ.
- **FR-011**: The filter of the conformance tests keeps a test when every construct it uses is in the accepted tables of
  003; the list of kept tests and the reason for each excluded one are written to
  `crates/rtc-types/conformance/selection.tsv` by `cargo xtask tsc-agree --select`.
- **FR-012**: Coverage by milestone: M0 checks functions, primitive types, object types, arrays, tuples, strings and
  control flow; M1 adds classes, generics, unions and narrowing, closures, async and generators, exceptions, enums,
  mapped and conditional types; M3 adds JSX and decorators. When this specification closes, every row of 003 is
  covered.

### Success criteria

- **SC-001**: Zero programs accepted by rt and rejected by the official compiler, over both corpora.
- **SC-002**: Error positions agree on 100 % of the rt corpus and on at least 99 % of the selected conformance tests;
  each remaining difference has its row in `crates/rtc-types/conformance/known-differences.md` with its cause, and the
  number only decreases.
- **SC-003**: Full check of `examples/modules-200` under 250 ms; incremental check after a body change under 50 ms, on
  8 host cores.
- **SC-004**: No unresolved type variable in the typed IR of the rt corpus.

## Edge cases

- Recursive type aliases: accepted when the official compiler accepts them and the recursion goes through an object or
  array type; otherwise `type::circular`.
- Modules that import each other: each one has the types of the others, whichever module the program starts with. A
  class may extend one of another module of the cycle, and an alias may name itself through another module.
- Overloads: the implementation signature is checked against each overload; calls pick the first matching overload as
  the official compiler does.
- Very large unions (over 100,000 members after distribution): `type::too-complex`, as the official compiler does.
