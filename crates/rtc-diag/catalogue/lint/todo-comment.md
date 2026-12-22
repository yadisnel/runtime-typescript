+++
severity = "error"
summary = "A comment leaves work for later."
help = "Do the work now, or open an issue and remove the comment."
+++

Nobody comes back to a `TODO`. What the comment asks for is a part of the change that wrote it, and a file with a dozen of them hides the one that matters. The rule finds `TODO`, `FIXME` and `XXX` in capital letters.

```ts wrong
// TODO: round the result
export const half = (n: number): number => n / 2;
```

```ts right
// The result keeps its decimals.
export const half = (n: number): number => n / 2;
```
