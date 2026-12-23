# Specification 019: Language core

**Branch**: `019-language-core` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M1 · **Source**: design
document figure 1 (language core: `Array`, `Map`, `String`, `Promise`, `JSON`, `Error`) and figure 11; decisions D-018,
D-034.

## Summary

The language core is the set of built-in objects every TypeScript developer expects: `Array`, `String`, `Map`, `Set`,
the weak references, `Number`, `Math`, `Boolean`, `BigInt`, the members of `Object`, `Function` and `Symbol` compatible
with fixed shapes, `Promise`, `JSON`, `Date`, `RegExp`, the iterator helpers, `ArrayBuffer` with the typed arrays and
`DataView`, `Intl`, the global functions and `console`. Each member listed in the contracts of this specification has
ECMAScript 2025 semantics (ECMA-402 for `Intl`), measured with the official conformance suite test262 filtered to the
strict subset, and an rt-specific note where rt adds something (types of indexes, inlining, per-core state). Members
not listed do not exist in rt; those that ECMAScript defines and rt rejects are rejected by 003 with a rewrite. Hot,
generic members are written in strict TypeScript under `std/lang/` so the compiler specializes them; members that
need the system or heavy algorithms (regular expressions, Unicode, ICU, formatting) are written in Rust in
`crates/rt-std-lang`.

## User stories

### Story 1: the built-ins I know behave as I know them (P1)

As a TypeScript developer, I want every built-in method to return what it returns in JavaScript, so that code and
knowledge carry over.

Independent test: the selected test262 tests and the corpora of 020 pass for every member of the contracts.

Acceptance scenarios:

1. Given `[3, 1, 2].toSorted()`, when evaluated, then the result is `[1, 2, 3]` and the original array is unchanged.
2. Given `new Intl.NumberFormat("es", { style: "currency", currency: "EUR" }).format(1234.5)` with `es` embedded, when
   evaluated, then the result is the one of the reference engine with the same ICU data version.

### Story 2: built-ins as fast as hand-written loops (P1)

As a developer, I want `xs.map(f).filter(g)` with literal callbacks to compile to a loop, so that I do not trade
clarity for speed.

Independent test: a benchmark of `map` and `filter` chains against hand-written loops; within 5 %.

Acceptance scenarios:

1. Given `xs.map(x => x * 2).filter(x => x > 10)` on `i32[]`, when compiled in release, then the generated code has no
   call to `map` or `filter` and no closure allocation.

### Story 3: rejected built-ins explain the alternative (P2)

As a developer, I want `Object.assign`, `Object.defineProperty`, `Reflect` or `String.prototype.substr` to fail with
the code and the rewrite of 003, so that I know what rt has instead.

## Requirements

### Functional requirements

- **FR-001**: Every member listed in the contracts of this specification exists with the signature of its contract
  and ECMAScript 2025 (or ECMA-402 2025) semantics, plus the rt note of its entry; members not listed do not exist.
- **FR-002**: The conformance suite is test262 at a pinned commit, filtered to the tests that use only constructs of
  003 and members of these contracts; the list of kept tests and the reason for each excluded directory are written to
  `crates/rt-std-lang/test262/selection.tsv` by `cargo xtask test262 --select`.
- **FR-003**: `Array` and `Array.prototype` members of `contracts/api-array.md`, with `i64` indexes, no holes, and
  inlining of literal callbacks in `map`, `filter`, `forEach`, `reduce`, `some`, `every`, `find`, `findIndex`.
- **FR-004**: `String` and `String.prototype` members of `contracts/api-string.md` over the representation of 004.
- **FR-005**: `Map`, `Set`, `WeakMap`, `WeakSet`, `WeakRef` and `FinalizationRegistry` of
  `contracts/api-keyed-collections.md`, as insertion-ordered tables per core; weak references and finalizers through
  the collector (011 FR-011).
- **FR-006**: `Number`, `Math`, `Boolean` and `BigInt` members of `contracts/api-number-math.md`; `Math.max` and
  `Math.min` keep integer types when every argument has the same integer type.
- **FR-007**: The members of `Object`, `Function` and `Symbol` of `contracts/api-object-function-symbol.md`; every
  other member of `Object` and `Reflect` is rejected by 003.
- **FR-008**: `Promise` of `contracts/api-promise.md` with the microtask ordering of 009 FR-005.
- **FR-009**: `JSON.parse` returns the tagged JSON value of 003 FR-015 and refuses nesting deeper than 512 levels with
  `SyntaxError` `ERR_JSON_DEPTH`; `JSON.stringify` is generated per static type
  when there is no function replacer, and is byte-identical to ECMAScript's output.
- **FR-010**: `Date` of `contracts/api-date.md`, with the time zone from `TZ` read once at startup (UTC by default,
  JD-012), zone data from 028, and `Date.now` from the core's cached clock.
- **FR-011**: `RegExp` of `contracts/api-regexp.md` with the ECMAScript syntax and semantics of the `regress` engine;
  literal patterns are validated at compile time with the errors of the official compiler (TS1499 to TS1538) and
  compiled once per core on first use;
  every match runs under the step limit of 056 (`ERR_REGEX_STEPS`).
- **FR-012**: Iterator helpers of `contracts/api-iterator.md`; chains of `map` and `filter` over arrays fuse into one
  loop.
- **FR-013**: `ArrayBuffer`, the twelve typed array classes with the shared `TypedArray.prototype` members, the base64
  and hex members of `Uint8Array`, and `DataView` of `contracts/api-typed-arrays.md`.
- **FR-014**: `Intl` of `contracts/api-intl.md` with the CLDR data of `rt-cldr` (D-050) and only the locales of `[i18n] locales` (D-034); a request
  for a locale that is not embedded resolves by ECMA-402 lookup to the best embedded one.
- **FR-015**: Global functions and `console` of `contracts/api-globals.md`; `console` lines go through the core's log
  buffer (038) and never interleave within a line.
- **FR-016**: Annex B members (`substr`, `anchor`, `big`, `escape`, `unescape`, `__defineGetter__` and the rest) are
  rejected with `strict::annex-b` and the standard alternative as the rewrite.
- **FR-017**: Every member written in `std/lang/` is itself strict TypeScript compiled with the program, and every
  member written in Rust is reached through `contracts/api-rt-abi.md` of 010 or the native declarations of
  `std/lang/native.ts`. A class that extends `Map`, `Set`, `Date` or `Iterator` extends the class of `std/lang/`, so
  `super` reaches its members and the library calls the ones the class overrides, as `new Map(entries)` calls `set`.
  The private members of that class are `#name`, which a member of the program with the same name does not meet.

### Success criteria

- **SC-001**: 100 % of the selected test262 tests pass on both targets in development and release builds.
- **SC-002**: The selection keeps every test262 test of the built-ins these contracts list that rt can express, and
  `selection.tsv` gives the reason of each one left out: a construct that 003 rejects, a type error of the official
  compiler, a member that is not in the contracts, a harness file that needs one of those, the flag of a module or of a
  test outside strict mode, or a proposal. The tests that the rewrite would change are at most 1 % of those kept. A
  member with no test kept has its own tests (T004).
- **SC-003**: Literal-callback chains of `map` and `filter` within 5 % of hand-written loops.
- **SC-004**: `JSON.stringify` of a 1 MB typed object graph at least 3 times faster than Node 24 on the same machine.

## Edge cases

- `Array.prototype.sort` with an inconsistent comparator: terminates and returns a permutation, as ECMAScript requires.
- `RegExp` catastrophic backtracking: the match ends with `ERR_REGEX_STEPS` past the step limit of 056 (FR-011), and the
  one of a request ends before that when the request's time limit (D-035) cancels it.
- `Intl` with a locale string that is not well-formed: `RangeError`, as ECMA-402 requires.
