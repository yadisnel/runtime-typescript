# Divergences from JavaScript

Each row is an observable difference between a program run by rt and the same program run as TypeScript by a
JavaScript engine. A difference is allowed only when the strict mode needs it to compile the program statically, or
when rt gives a stronger guarantee. Each one has its test in `tests/differential/divergences/` of the compiler (020),
which checks rt's behaviour and documents the engine's.

| Id | Construct | JavaScript | rt | Reason | Decision |
| --- | --- | --- | --- | --- | --- |
| JD-001 | `i64` and `u64` values beyond ±2^53 | Rounded to the nearest `number` | Exact | Native 64-bit integers | D-016 |
| JD-002 | Integer overflow in `i32`, `i64`, `u8`, `u32`, `u64` | No overflow (`number` grows) | Error in development builds, modular arithmetic in release builds | Native integer arithmetic, as in Rust | D-016 |
| JD-003 | Lone surrogate written to the network or disk | Written as is by APIs that accept it | Replaced by U+FFFD | Output is always valid UTF-8 | D-018 |
| JD-004 | `throw` of a value that is not an `Error` | Allowed | Does not compile (`strict::throw-non-error`); one of type `unknown` throws a `TypeError` with the code `ERR_BAD_CAST` | Exceptions carry a stack trace and a type | 005 |
| JD-005 | Uncaught exception in a request handler | Process-wide handler or crash | 500 response, log with the stack trace, the core goes on | One request never brings a core down | 005 |
| JD-006 | Writing to an array index greater than its length | Creates holes | Throws `RangeError` with code `ERR_INDEX_GAP` | Arrays have no holes | 003 |
| JD-007 | `new Array(n)` without elements | Array of `n` holes | Does not compile (`strict::array-holes`); `Array.from({ length: n }, f)` | Arrays have no holes | 003 |
| JD-008 | `==` and `!=` between values that are not `null` or `undefined` | Type coercion | Does not compile (`strict::loose-equality`) | Coercion depends on run-time types | 003 |
| JD-009 | `arguments` | Array-like object of the call | Does not compile (`strict::arguments`); rest parameters | Fixed shapes | 003 |
| JD-010 | Unhandled promise rejection | Process warning or exit, depending on the engine | Logged with its stack trace; inside a request it becomes a 500 | One request never brings a core down | 016 |
| JD-011 | `Object.keys` and `JSON.stringify` order on an object of a class or of a declared object type | Insertion order | Declaration order of the fields, the array indices first | Fixed shapes; both orders match when the fields are written in declaration order | 003 |
| JD-012 | `Date` without a time zone in `rt build` executables | The host's zone | UTC unless `TZ` is set, read once at startup | Reproducible output across machines | 019 |
| JD-013 | `Math.random` | Engine-specific generator | xoshiro256** seeded per core from the OS; `rt test --seed` makes it deterministic | Reproducible tests | 019 |
| JD-014 | Property access on a value whose type has no such field | `undefined` | Does not compile | Fixed shapes | 003 |
| JD-015 | Non-null assertion `x!` on `null` or `undefined` | No check; the value flows on | Throws `TypeError` with code `ERR_NULL_ASSERTION` | Stronger guarantee; the type says the value is present | 003 |
| JD-016 | Module-level mutable state | One copy per process | One copy per core; deeply immutable values shared | Shared-nothing cores (principle II) | 003 |
| JD-017 | `CompressionStream` and `DecompressionStream` with `"brotli"` | Not a standard format name | Supported | Extension that changes nothing existing | 021 |
| JD-018 | Annex B members (`substr`, `escape`, HTML methods of `String`) | Available | Do not compile (`strict::annex-b`) | Legacy web compatibility features; standard alternatives exist | 019 |
| JD-019 | `parseInt(s, radix)` with a radix other than 2, 4, 8, 10, 16 or 32, on more digits than a double holds | An approximation the standard leaves to each engine; V8 folds 32-bit parts into a double, rounding once on arm64 (fused multiply-add) and twice on x64 | The same approximation with one rounding on every target, equal to V8 on arm64 | The same program gives the same number on both targets | 004 |
| JD-020 | `bigint` results over 2^20 bits | An engine-defined limit: 2^30 bits in V8 | Throws `RangeError` with code `ERR_BIGINT_RANGE` | The standard leaves the limit to each engine; one multiplication must not hold a core for minutes. SpiderMonkey has the same limit | 010 |
| JD-021 | A method that uses `this`, read as a value and called without an object | Runs up to the first use of `this`, which is `undefined` | Throws `TypeError` with code `ERR_NULL_ASSERTION` at the call | The value holds no object to run the method on | 009 |
| JD-022 | `JSON.parse` of a text nested deeper than 512 levels | Parsed, up to the memory or the stack of the engine | Throws `SyntaxError` with code `ERR_JSON_DEPTH` | A short text from the network must not take the stack of a core | 019 |
| JD-023 | The names of a browser page (`document`, `window`, `localStorage`, `XMLHttpRequest` and the rest of what `lib.dom.d.ts` declares and 021 does not define), and `WebSocket`, `EventSource` and `BroadcastChannel` as globals | Available in a browser | Do not compile (`strict::missing-library`) | A server has no page. The sockets, the event stream and the channels are in `rt:ws`, `rt:sse` and `rt:core`, and the message names the module | 003, 021 |
| JD-024 | `Event.prototype.eventPhase`, and the constants of `Event` and `DOMException` (`Event.AT_TARGET`, `DOMException.ABORT_ERR`) | Available | Do not compile | An `EventTarget` of rt has no tree, so an event has one phase. `name` tells one `DOMException` from another | 021 |
| JD-025 | The reason given to `abort`, `cancel` and the `error` of a stream | Any value | An `Error` | Whoever reads the signal or the stream gets the reason thrown. A `throw` of rt takes an `Error` (003) | 021 |
| JD-026 | `Object.values` and `Object.entries` when a property missing from the type has a value of none of the declared types, or when the shape of an `unknown` value cannot be found | Include the property | Throw `TypeError` with code `ERR_BAD_CAST` | The elements of the result have the declared types. TypeScript accepts the program and the list holds a value of another type | 019 |
| JD-027 | A write to an object after `Object.freeze`, through a name whose type is not `Readonly` | Throws `TypeError` | Changes the object | `freeze` gives a `Readonly` type, which refuses the write when compiling. A check at every write would cost every program | 019 |
| JD-028 | `Object.isFrozen` of a function | `false` until it is given to `Object.freeze` | `true` | A function has no property that a program can write | 019 |
| JD-029 | `call`, `apply` or `bind` of a method that uses `this`, with an object of another class | Runs with that object as `this` | Throws `TypeError` with code `ERR_BAD_CAST` at the call | The code of the method knows where its class keeps each field | 019 |
| JD-030 | A read of a property that has only a setter, through a name whose type does not admit `undefined` | Gives `undefined` | Throws `TypeError` with code `ERR_BAD_CAST` | TypeScript gives the read the type of the setter's parameter, which leaves out `undefined` | 009 |
| JD-031 | `value as T` of a value that is no `T`, when `T` is a subclass or some members of the union that `value` has | Gives the value | Throws `TypeError` with code `ERR_BAD_CAST` | Compiled code reads the value as a `T`, so a wrong one would read other memory (003) | 009 |
| JD-032 | `Object.keys(E)`, `Object.values(E)` of an enum with a computed member | The name of the value of that member is a property too | That name is not in the list; `E[n]` still gives it | The properties of an object are known when it is compiled (009) | 009 |
| JD-033 | `Date.parse` and `new Date` of a text that is not in the format of ECMAScript nor in that of `toString` or `toUTCString`: `"12/22/2026"`, `"Dec 22, 2026"`, `"2026-02-30"` | What each engine guesses | An invalid date | The standard leaves those texts to the engine: V8 takes `"2026-02-30"` as 2 March | 019 |
| JD-034 | `toJSON` of an invalid `Date` | Gives `null` | Throws `RangeError` with code `ERR_DATE_INVALID` | TypeScript declares that it gives a `string`. `JSON.stringify` writes `null` for that date, as the standard says | 019 |
| JD-035 | `getTimezoneOffset` at an instant whose offset has seconds, as Madrid before 1901 | V8 gives whole minutes, 14 | The quotient of the standard, 14.733333333333333 | ECMAScript divides the difference by the milliseconds of a minute | 019 |
| JD-036 | `Array.isArray(value)` where `value` is an `unknown` that holds an array of another type, as `const value: unknown = [1, 2]` | `value` is that array | `value` is a copy of it, with its elements as `unknown`: a write to one does not reach the other. An array of `JSON.parse` is not copied | The elements of a `number[]` have no room for a value of another type | 003 |
| JD-037 | The reviver of `JSON.parse` gives `undefined` for an element of an array | The array gets a hole there | The element is `undefined` | Arrays have no holes (JD-006) | 019 |
