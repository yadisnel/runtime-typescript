# Contract: inlining limits

The analysis runs before the lowering, so it counts instructions on the typed IR: one for each expression that is not a
name, `this` or an assertion of its type, and one for each statement that branches, loops, returns or throws.

| Rule | Limit |
| --- | --- |
| Small function | 40 IR instructions |
| Called once | always, unless recursive |
| Closure argument of a known higher-order function | always, when the closure is a literal at the call site |
| Total growth per function | 4 × its original size |
| Recursion | never inlined into itself |
| Release builds | the same limits, then LLVM's own inliner (052) |
