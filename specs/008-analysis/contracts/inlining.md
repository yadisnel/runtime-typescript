# Contract: inlining limits

| Rule | Limit |
| --- | --- |
| Small function | 40 IR instructions |
| Called once | always, unless recursive |
| Closure argument of a known higher-order function | always, when the closure is a literal at the call site |
| Total growth per function | 4 × its original size |
| Recursion | never inlined into itself |
| Release builds | the same limits, then LLVM's own inliner (052) |
