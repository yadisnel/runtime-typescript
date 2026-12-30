# Contract: program generator

| Element | Generated forms |
| --- | --- |
| Types | primitives, the integer types `u8`, `i32`, `u32`, `i64` and `u64`, object types, classes with inheritance, unions, arrays, tuples, `Map`, `Set` |
| Statements | declarations, assignments, `if`, `switch`, loops with bounded counts, `try` and `finally`, `return`, `throw` |
| Expressions | arithmetic, comparisons, string operations, calls, closures, method calls, optional chaining, spread, templates |
| Async | `async` functions, `await` of resolved and rejected promises, `Promise.all`, ordering of `then` |
| Sorting | `sort` with a comparator that puts `NaN` last; with one that gives `NaN`, ECMAScript leaves the order to each engine |
| Output | every value printed through `console.log` with `JSON.stringify` or `String` |
| Limits | depth 6, 200 statements, integers whose operations stay in the range of their type and within ±2^53, loops bounded by constants |
