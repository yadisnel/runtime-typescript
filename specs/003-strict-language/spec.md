# Specification 003: Strict language

**Branch**: `003-strict-language` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: design
document chapter 3 (3.1) and section 2.2; decisions D-010, D-016, D-017.

## Summary

rt accepts a subset of TypeScript chosen so that every construct has a static, efficient translation. The general rule
is the one of chapter 3: if the compiler cannot know the shape of a value at compile time, the program does not
compile. This specification defines the subset construct by construct: what is accepted and how it is compiled, what is
accepted with limits, and what is rejected, each rejection with its diagnostic code and its suggested rewrite. It also
defines the semantics rt adds to TypeScript that a reader of the code must know: module state is per core, arrays have
no holes, non-null assertions are checked. It fixes the `tsconfig.json` and the `rt-env.d.ts` that make every rt
program valid for the official TypeScript compiler. The checker (007), the analysis (008) and the lowering (009)
implement these rules; the diagnostics catalogue (016) gives each code its message.

## User stories

### Story 1: valid TypeScript that compiles to native code (P1)

As a TypeScript developer, I want every construct of the accepted table to compile and behave as in JavaScript, so that
I can write rt code with what I already know.

Why this priority: it is the language itself.

Independent test: the corpus `crates/rtc-tests/strict/accepted/` has one program per accepted row; each compiles, runs
and prints the same output as under the reference engine of 020.

Acceptance scenarios:

1. Given a program with a class hierarchy, a discriminated union and a generic function, when it is compiled, then it
   builds without diagnostics and its output matches the reference engine.
2. Given any program of the corpus, when the official TypeScript compiler checks it with the `tsconfig.json` of this
   specification, then it reports no error.

### Story 2: every rejection explains itself (P1)

As a TypeScript developer, I want every construct the strict mode rejects to fail with a precise diagnostic and a
rewrite I can apply, so that I learn the subset by compiling.

Why this priority: section 4.3 makes diagnostics part of the product.

Independent test: the corpus `crates/rtc-tests/strict/rejected/` has one program per rejection code with the expected
diagnostic in a sibling `.expected` file; `cargo xtask strict-suite` compares them byte for byte.

Acceptance scenarios:

1. Given `const n = counters[route]` where `counters` is an object type, when compiled, then the diagnostic is
   `strict::dynamic-key` at the span of `counters[route]` with the help that suggests `HashMap` from `rt:collections`.
2. Given a program that uses `any`, when compiled, then the diagnostic is `strict::any` at the annotation, and the help
   suggests the concrete type or `unknown` narrowed by a guard.

### Story 3: the editor and the official compiler agree (P2)

As a developer using an ordinary editor, I want a project created by `rt new` to type-check in my editor without
plugins, so that completion and errors work from the first minute.

Why this priority: principle I promises unchanged tools.

Independent test: run the official compiler on a project created by `rt new` with every `rt:*` module imported.

Acceptance scenarios:

1. Given a new project, when `tsc --noEmit -p .` runs, then it exits 0.
2. Given `let total: i64 = 0`, when the official compiler checks it, then there is no error, and rt compiles it as a
   native 64-bit integer.

### Story 4: module state on each core (P2)

As a developer, I want module-level variables to be per core, so that I can keep caches and counters without locks,
and I want the compiler to tell me when module state is shared and immutable.

Why this priority: section 5.1 says only immutable memory is shared.

Independent test: a module with `let hits = 0` incremented by a handler; four cores; each core's value counts only its
own requests.

Acceptance scenarios:

1. Given `let hits = 0` at module level, when two cores handle requests, then each has its own `hits`.
2. Given `const table = [1, 2, 3] as const` at module level, when inspected in the executable, then it lives once in
   read-only memory.

## Requirements

### Functional requirements

- **FR-001**: Every program rt accepts is valid TypeScript for the official compiler at the version pinned in
  `scripts/fetch-pinned.sh`, with the `tsconfig.json` of `contracts/project-config.md`.
- **FR-002**: The compiler accepts every construct of the "Accepted" table of `contracts/strict-rules.md`, with the
  translation that table gives.
- **FR-003**: The compiler accepts every construct of the "Accepted with limits" table only within its limit, and
  rejects it beyond the limit with the code of its row.
- **FR-004**: The compiler rejects every construct of the "Rejected" table with the diagnostic code of its row, the span
  of the construct, the reason and the suggested rewrite of the row.
- **FR-005**: Generic functions, classes and types are monomorphized: one specialized copy per concrete type argument
  list reachable from `main`, routes and tests (008).
- **FR-006**: Classes compile to structs with fields at fixed offsets and a vtable only for methods that some subclass
  overrides; single inheritance, `abstract`, `implements`, `static` members and blocks, accessors, parameter properties,
  `readonly`, `#private` and `private` are accepted.
- **FR-007**: Object literals with a known type compile to anonymous structs; two object types with the same fields in
  the same order share one layout.
- **FR-008**: Discriminated unions compile to tagged unions; narrowing by `typeof`, `instanceof`, `in` with a literal
  key, equality on the discriminant, user-defined type guards and assertion functions is accepted.
- **FR-009**: Unions of primitives and `T | null | undefined` compile to a value with a tag or a nullable pointer (010).
- **FR-010**: Closures compile to a struct with the captured variables and a function pointer, and are inlined when the
  callee is known (008, 009).
- **FR-011**: `async`, `await`, generators, async generators, `for await` and `using` / `await using` compile to
  stackless state machines (009).
- **FR-012**: Destructuring, array spread, rest parameters, default parameters, template literals, tagged templates,
  optional chaining, nullish coalescing, logical assignment, exponentiation, labelled statements and `switch` are
  accepted and lowered to simple operations.
- **FR-013**: Object spread `{ ...a, b }` is accepted only when the resulting type is known; it compiles to a
  field-by-field copy.
- **FR-014**: `throw` accepts only values whose type is `Error` or a subclass, or `unknown`, which is checked when it is
  thrown; the variable of `catch` has type `unknown`, as with `useUnknownInCatchVariables` (005).
- **FR-015**: `JSON.parse` returns `unknown` backed by a tagged JSON value; on that value, and only on it, narrowing with
  `typeof`, `Array.isArray` and `"key" in value` followed by `value.key` is accepted (019).
- **FR-016**: Module-level bindings are instantiated once per core, in module order, before `main` or the first request
  of the core; a module-level binding whose value is deeply immutable (a literal, an `as const` value, a frozen object
  of literals, a `comptime` result) is placed once in read-only memory and shared by every core.
- **FR-017**: Top-level `await` is accepted in `src/main.ts`, in scripts run by `rt run` and in tests, and rejected
  elsewhere with `strict::top-level-await`.
- **FR-018**: Reading an array index beyond its length yields `undefined` (the type of `arr[i]` is `T | undefined`);
  writing at index `length` appends; writing beyond it throws `RangeError` with code `ERR_INDEX_GAP`; setting `length` to
  a larger value throws the same error (JD-006).
- **FR-019**: The non-null assertion `x!` compiles to a check that throws `TypeError` with code `ERR_NULL_ASSERTION`
  when `x` is `null` or `undefined` (JD-015).
- **FR-020**: Standard decorators (not `experimentalDecorators`) on classes, methods, accessors, getters, setters and
  fields are accepted when the decorator expression is a reference or a call to a function imported or declared at
  module level; they are applied once per core at module initialization, and a class decorator may not return a class
  of a different shape (`strict::decorator-shape`).
- **FR-021**: `import()` with a string literal is accepted only in code that reaches the client (islands, 043); on the
  server it is rejected with `strict::dynamic-import`.
- **FR-022**: Enums (numeric, string and `const`) compile to constants; the reverse mapping `Enum[n]` of a numeric enum
  compiles to a static table.
- **FR-023**: `Object.keys`, `Object.values`, `Object.entries` and `Object.freeze` on a fixed shape are accepted:
  keys compile to a static array in declaration order; values and entries to arrays whose element type is the union
  of the field types.
- **FR-024**: `import.meta.url`, `import.meta.filename` and `import.meta.dirname` are compile-time constants with the
  source path of the module.
- **FR-025**: Every `rt new` project has the `tsconfig.json` and `rt-env.d.ts` of `contracts/project-config.md` and
  `contracts/api-rt-env.md`; `rt check` warns with `project::tsconfig-drift` when the project's `tsconfig.json` changes
  a required option. Every module sees the names of `rt-env.d.ts` without an import, unless it declares them; `rt
  check` and `rt build` read them from the toolchain, so an older file in the project changes nothing.
- **FR-026**: JSX is accepted with `jsx: "react-jsx"` and `jsxImportSource: "rt:ui"`; its semantics belong to 042.
- **FR-027**: The suite `cargo xtask strict-suite` runs every accepted program (compile, run, compare with the reference
  output) and every rejected program (compare the diagnostic with its `.expected` file).

### Success criteria

- **SC-001**: Every row of the three tables of `contracts/strict-rules.md` has at least one program in the suite; the
  suite passes in development and release builds.
- **SC-002**: The official compiler accepts 100 % of the accepted corpus with the project configuration.
- **SC-003**: Every rejection diagnostic of the suite carries a rewrite; applying the rewrite by hand to the rejected
  program yields a program that compiles (checked for each code with a `.fixed.ts` sibling).
- **SC-004**: A survey of the 200 most used functions of the standard library examples (`examples/`) compiles with no
  `strict::*` diagnostic.

## Edge cases

- A generic function instantiated with a type that contains `unknown`: rejected at the instantiation site with
  `strict::unknown-escape`, pointing at both the call and the generic parameter.
- A class that implements two interfaces with the same method name and different signatures: the official compiler
  rejects it first; rt reports the same position.
- A recursive generic (`List<List<T>>` growing without bound): monomorphization stops at depth 64 with
  `strict::generic-depth`.
- An index read with a key of a literal union type (`obj[k]` with `k: "a" | "b"`): accepted, compiled to a switch;
  the key is static.
