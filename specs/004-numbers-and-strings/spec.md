# Specification 004: Numbers and strings

**Branch**: `004-numbers-and-strings` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**:
design document sections 3.2 and 3.3; decisions D-016, D-018.

## Summary

In JavaScript every number is a 64-bit float. rt keeps that meaning for `number` and adds native integer and float
types (`i32`, `i64`, `u8`, `u32`, `u64`, `f32`) that are aliases of `number` for TypeScript and real machine types for
the compiler. This specification fixes their semantics: literals, implicit lossless widening, explicit conversions,
operator result types, overflow (an error in development builds, modular arithmetic in release builds), integer
inference for plain `number` variables that never changes an observable result, and the formatting and parsing of
numbers as ECMAScript does, digit for digit. It also fixes the representation of strings: WTF-8 with the byte length and the
UTF-16 length stored, an ASCII flag, a lazy index for UTF-16 positions, and comparison in UTF-16 code-unit order so
that sorting gives the same result as in JavaScript. The functions of `rt:num` are in 022 and the methods of `String`
in 019.

## User stories

### Story 1: native integers where I ask for them (P1)

As a developer, I want `i32` and `i64` values to be machine integers, so that counters, indexes and sums run at native
speed.

Why this priority: section 3.2 names this as the reason for the numeric types.

Independent test: the example `sum(xs: i32[]): i64` of section 3.2 compiles to a loop of integer additions with no
float conversion (checked in the generated code), and its result matches the reference engine for inputs within ±2^53.

Acceptance scenarios:

1. Given `let total: i64 = 0; for (const x of xs) total += x;` with `xs: i32[]`, when compiled, then the loop uses an
   integer add and a sign extension, and no float instruction.
2. Given `const k: i32 = 3_000_000_000`, when compiled, then the diagnostic is `num::literal-range` at the literal.

### Story 2: overflow is caught in development (P1)

As a developer, I want integer overflow to throw in development builds and wrap in release builds, as in Rust, so that
bugs surface early and release code stays fast.

Independent test: `i32` addition of `2_147_483_647 + 1` throws `RangeError` `ERR_INT_OVERFLOW` under `rt dev` and gives
`-2147483648` under `rt build --release`.

Acceptance scenarios:

1. Given a development build, when an `i64` multiplication overflows, then `RangeError` with code `ERR_INT_OVERFLOW`
   is thrown with the TypeScript line in its stack.
2. Given a release build, when the same multiplication runs, then the result is the 64-bit wrapped value.

### Story 3: plain numbers stay JavaScript numbers (P1)

As a developer porting code, I want `number` code to give the results it gives in JavaScript, even where rt
uses integers inside, so that I do not have to think about it.

Independent test: the numeric corpus of 020 runs with integer inference on and off and both outputs equal the
reference engine.

Acceptance scenarios:

1. Given `for (let i = 0; i < arr.length; i++)`, when compiled, then `i` is an `i64` register.
2. Given `let x = 0; x = x * 3 + 1` in an unbounded loop, when compiled, then `x` stays `f64` because its range is not
   proven.

### Story 4: strings in UTF-8 with JavaScript semantics (P1)

As a developer, I want strings to behave as in JavaScript (length, indexes, comparison, surrogates) while being UTF-8
inside, so that HTTP, JSON and HTML need no conversion.

Independent test: the string corpus of 020 (indexes, `length`, `charCodeAt`, `codePointAt`, slicing through surrogate
pairs, sorting mixed BMP and astral characters) equals the reference engine.

Acceptance scenarios:

1. Given `"a😀b".length`, when evaluated, then it is 4, and `"a😀b".charCodeAt(1)` is `0xD83D`.
2. Given `["｡", "\u{1F600}"].sort()`, when evaluated, then the order is the one of JavaScript (`"\u{1F600}"`
   first), different from UTF-8 byte order.
3. Given a string with a lone surrogate written to a socket, when the bytes are read, then the surrogate is `EF BF BD`.

## Requirements

### Functional requirements

- **FR-001**: The types `i32`, `i64`, `u8`, `u32`, `u64`, `f32` and `f64` are native types with the ranges and sizes of
  `contracts/numeric-semantics.md`; `number` is `f64`.
- **FR-002**: A numeric literal assigned to an integer type must be an integer within its range, otherwise the
  diagnostic is `num::literal-range` or `num::literal-fraction`.
- **FR-003**: Implicit conversions are only the lossless widenings of the widening matrix of the contract; any other
  mix of numeric types in an assignment, argument or return is `num::implicit-narrowing` with the explicit conversion
  as the rewrite.
- **FR-004**: Binary arithmetic between two values of the same integer type gives that type; between two different
  types it gives the smallest type both widen to without loss, or `num::mixed-operands` when none exists (for example
  `u64` and `i64`).
- **FR-005**: `/` and `%` follow the operator table of the contract: `/` on integers gives `f64` (JavaScript result);
  integer division is `idiv` of `rt:num`; `%` on integers gives the integer remainder with the sign of the dividend, as
  JavaScript does for the same values.
- **FR-006**: Integer overflow of `+`, `-`, `*`, unary `-`, `++`, `--` and the compound assignments throws `RangeError`
  with code `ERR_INT_OVERFLOW` in development builds and wraps modulo 2^n in release builds; division by zero on
  `idiv` and `irem`, and `%` of two integers when the second is 0, throw `RangeError` `ERR_DIV_ZERO` in both.
- **FR-007**: Bitwise operators on `i32`, `u32`, `i64`, `u64` and `u8` operate natively on that width; on `number` they
  follow ECMAScript `ToInt32` and `ToUint32`.
- **FR-008**: A variable of type `number` is held as an `i64` register only when the analysis of 008 proves that every
  value it takes is an integer within ±(2^53 − 1) and never `-0`; otherwise it is `f64`. An operation that reads it and
  can give `-0`, `NaN`, a fraction or a value out of that range (`i / 2`, `-i`) is done on `f64`. The result is never
  observable.
- **FR-009**: Conversion of a number to a string follows ECMAScript `Number::toString` (shortest round-trip
  digits, exponent thresholds, `-0` printed as `0`), and `toString(radix)`, `toFixed`, `toExponential` and
  `toPrecision` follow ECMAScript; integer types print their exact decimal value.
- **FR-010**: Parsing (`Number(s)`, `parseFloat`, `parseInt`, the unary `+` on strings) follows ECMAScript,
  including whitespace, `Infinity`, binary, octal and hex prefixes and correct rounding.
- **FR-011**: Strings are immutable WTF-8 sequences with the layout of `contracts/string-representation.md`: byte
  length, UTF-16 length, an ASCII flag and a hash computed lazily.
- **FR-012**: `length` and every index of the `String` API count UTF-16 code units; for an ASCII string the byte offset
  is the index; otherwise a lazy index is built on first use and kept with the string: one entry every 64 code units,
  with the byte offset and the UTF-16 position of the code point that holds that unit (a surrogate pair split by the
  64-unit mark starts one unit earlier, which the offset alone cannot tell).
- **FR-013**: String comparison (`<`, `>`, `<=`, `>=`, `localeCompare` without locale, default `Array.prototype.sort`)
  follows UTF-16 code-unit order; equality and hashing compare bytes.
- **FR-014**: A lone surrogate is stored as its 3-byte WTF-8 encoding; whenever a string leaves the process (socket,
  file, process arguments, environment, the logs) it is converted to UTF-8 with U+FFFD in place of each lone surrogate.
- **FR-015**: String literals and the strings of `comptime` results are stored once in read-only memory with their
  lengths and flags precomputed; concatenation of literals is folded at compile time.
- **FR-016**: Concatenation produces a new string; a sequence of concatenations into one variable inside a loop is
  compiled to an append buffer when the analysis proves no intermediate value escapes (008).
- **FR-017**: `bigint` is an arbitrary-precision integer with ECMAScript semantics; literals `123n` and mixed-type errors
  follow TypeScript.

### Success criteria

- **SC-001**: The numeric and string corpora of 020 give the same output as the reference engine on both targets, in
  development and release builds.
- **SC-002**: A sum of 10^8 `i32` values into an `i64` runs at least 4 times faster than the same loop over `number`
  in Node 24 on the same machine.
- **SC-003**: Formatting and parsing match ECMAScript for the 10^7 random doubles and the edge values (subnormals,
  powers of ten, `2^53 ± 1`) of the test corpus.
- **SC-004**: Taking `length` of a string is O(1); indexing an ASCII string is O(1); indexing a non-ASCII string is
  O(1) amortized after the first access.

## Edge cases

- `-0`: an `f64` value; `Object.is(-0, 0)` is false; integer types have no `-0` and converting `-0` to `i32` gives 0.
- `NaN` and infinities converted to an integer type with `i32(x)`: `RangeError` `ERR_NOT_FINITE` (022).
- A string longer than 2^32 − 1 bytes: `RangeError` `ERR_STRING_TOO_LONG`, as engines limit string length.
- Mixed `u64` and `i64` arithmetic: rejected at compile time (`num::mixed-operands`) with the conversion as rewrite.
