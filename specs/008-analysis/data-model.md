# Data model: 008 Analysis

| Table | Key | Value |
| --- | --- | --- |
| Shapes | object literal or class, with its type arguments | field list with offsets, size, alignment, presence bitmap size, shape id |
| Instantiations | function and the type arguments in force in it; `unknown` for a generic function used as a value | instantiation id, merged-into id |
| Call targets | call node | the function (direct); a vtable slot and the methods it may be; a method for each class, told by its type id; a function value; one of those or native code; native code; each with its reason |
| Live code | none | the functions, classes, module bindings and string literals that go into the executable |
| Inline | call node; for a closure given to native code, the closure node | function id, inline yes or no, reason |
| Number representation | binding id | proof kind (literal, induction, range) of an `i64`; a binding that is not in the table is `f64` |
| Allocation region | allocation node and what it makes (object, array, object of a class, closure, cell, state, string, native, element) | `stack`, `arena`, `heap`, `both` with reason |
| Runs | function id | inside requests, outside, or both; compiled once, twice or with a branch |
| Purity | function id | `pure`, `reads-only`, `impure` |
| Concatenation loops | loop node, the outermost that only appends | buffer variables, each with its append nodes |

A receiver whose type every object of the library could fit (types are structural) has no direct call: `Mixed` tells the
classes of the program from native code by the type id.
