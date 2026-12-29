+++
severity = "error"
summary = "A function given to `comptime` threw an error."
help = "Correct the function, or catch the error in it and return something else."
+++

The functions given to `comptime` run while your program is built. An error that nothing catches stops the build at the
call. The note has the calls where it was thrown, with the innermost first.

```ts
function port(text: string): number {
  const value = Number(text);
  if (Number.isNaN(value)) throw new Error(`${text} is not a port`);
  return value;
}
export const chosen = comptime(() => port("8080"));
```
