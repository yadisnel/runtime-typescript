+++
severity = "error"
summary = "`eval` runs code that does not exist when the program compiles."
help = "Write the code as a function."
+++

An rt executable holds machine code and no compiler, so there is nothing that could run a string. This has no equivalent in rt. If you evaluate formulas your users write, parse them and compute the result with your own functions.

```ts wrong
const result: unknown = eval("1 + 2");
export { result };
```

```ts right
const result = 1 + 2;
export { result };
```
