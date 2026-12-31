# Contract: inlining limits

The analysis runs before the lowering, so it counts instructions on the typed IR: one for each expression that is not a
name, `this` or an assertion of its type, and one for each statement that branches, loops, returns or throws.

| Rule | Limit |
| --- | --- |
| Small function | 40 IR instructions |
| Small function once it has the code of those it calls | 500 instructions of the lowered IR; a larger one stays a call |
| Function as short as its call | always up to 4 IR instructions with the code that it has taken in, unless recursive; it is no growth |
| Called once | always, unless recursive |
| Closure argument of a known higher-order function | always, when the closure is a literal at the call site and the function calls it before it returns (`then` does not); the function is inlined with it |
| Methods told apart by the class of the receiver | together, when all of them could be inlined alone; their sizes are added |
| Closure written in an argument of an inlined function, by itself or in an object literal | always, unless it waits |
| Closure that the code around it calls in several places | up to 500 instructions of the lowered IR once it has the code of those it calls; a larger one stays a closure, since each call would take a copy |
| Total growth per function | 4 × its original size, counted over the small functions, each with the code that it has taken in itself; one called once leaves no copy behind |
| Recursion | a function that reaches itself through calls is never inlined |
| `async` functions and generators | never: they have a state of their own |
| Release builds | the same limits, then LLVM's own inliner |

## Functions that a binding holds

A release build calls by its name the function that a binding of the top level always holds, as in
`const area = (side: number) => side * side` or `i32.tryParse = …`, and then the limits above apply to the call. The
binding is stored once in the program, by the code that starts the modules and on every path of it, and the function
captures nothing. Its value stays in the binding, so one with 40 instructions or more is not inlined even if nothing
else calls it. A development build calls it through its value: with another function in the binding, only the module
of the binding is compiled again.

## Chains of `map` and `filter`

`xs.map(f).filter(g)` over an array is one loop that makes only the last array. Each function runs for an element before
any of them runs for the next one, so the calls of a chain are joined from the last one backwards while all of this is
true:

- The function is an arrow or a function expression written in the call and inlined there, has no rest parameter and
  takes two parameters at most. The third one would be the array that the chain does not make.
- Its purity is not `impure`, and it writes to no object it is given.
- One function of the chain, at most, may throw or go on for ever. The others hold only literals, names, properties
  that no getter of a class answers, conditionals, array and object literals, and operators whose operands are texts,
  numbers, booleans, `null` or `undefined`.

The second parameter is the position in the array that the function would get: after a filter, how many elements the
filter took before.

## Numbers of the top level

A release build puts the number of a module binding, such as `const DAY = 24 * 60 * 60`, in each place that reads it, once
the functions are inlined. The memory of the core that has the binding is not read there. All of this is true of the
binding:

- The program stores it once, in the code that starts the modules and on every path of it.
- What it stores is a number or an operation between numbers that are known, among them those of other bindings.

Code that may run before the binding has its value still asks for it first, and throws its error. A build without
`--release` keeps the reads: a change of the number would compile again each module that has one.
