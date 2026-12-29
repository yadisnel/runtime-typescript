+++
severity = "error"
summary = "A function given to `comptime` uses a variable whose value the build does not know."
help = "Move the value to a `const` of the module, or to another `comptime` call."
+++

The build runs the function given to `comptime` before your program starts. It has the constants of the module, the
functions that they call and the results of other `comptime` calls. A parameter, a local variable or a variable that
your program assigns again has no value yet.

The function itself has to be known too: write it in the call, or give the name of one that is declared.

```ts wrong
export function squares(size: number): readonly number[] {
  return comptime(() => [size, size * size]);
}
```

```ts right
const SIZE = 12;
const table = comptime(() => [SIZE, SIZE * SIZE]);
export function squares(): readonly number[] {
  return table;
}
```
