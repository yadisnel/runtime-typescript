+++
severity = "error"
summary = "`new Function` builds a function from strings."
help = "Write the function in the source."
+++

The body is a string that only exists when the program runs. An rt executable has no compiler to turn it into machine code. Write the function in the source. To choose among several, use a parameter or a map of functions.

```ts wrong
const add = new Function("a", "b", "return a + b");
export { add };
```

```ts right
const add = (a: number, b: number): number => a + b;
export { add };
```
