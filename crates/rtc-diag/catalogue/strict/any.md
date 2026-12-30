+++
severity = "error"
summary = "The type `any` turns off type checking."
help = "Name the concrete type, or use `unknown` and narrow it before you read the value."
+++

A value of type `any` has no shape, so rt cannot decide at compile time where its fields are or which function a call reaches. Every value in rt has a type the compiler knows. When you cannot know the type until the program runs, as with parsed JSON, use `unknown`. You can pass such a value around. A guard such as `typeof` or `Array.isArray` gives it a type inside the branch.

The library of TypeScript gives some values as `any`, such as the reason of a rejected promise. You can pass them around too. A guard such as `error instanceof Error` has to come before you read a member, call the value or do arithmetic with it.

```ts wrong
function parse(text: string): any {
  return JSON.parse(text);
}
export { parse };
```

```ts right
function parse(text: string): number {
  const value: unknown = JSON.parse(text);
  return typeof value === "number" ? value : 0;
}
export { parse };
```
