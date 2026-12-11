# Contract: program generator

| Element | Generated forms |
| --- | --- |
| Types | primitives, numeric types of `rt:num`, object types, classes with inheritance, unions, arrays, tuples, `Map`, `Set` |
| Statements | declarations, assignments, `if`, `switch`, loops with bounded counts, `try` and `finally`, `return`, `throw` |
| Expressions | arithmetic, comparisons, string operations, calls, closures, method calls, optional chaining, spread, templates |
| Async | `async` functions, `await` of resolved and rejected promises, `Promise.all`, ordering of `then` |
| Output | every value printed through `console.log` with `JSON.stringify` or `String` |
| Limits | depth 6, 200 statements, integer literals within ±2^53, loops bounded by constants |
