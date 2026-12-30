+++
severity = "error"
summary = "The type `any` turns off type checking."
help = "Name the concrete type, or use `unknown` and narrow it before you read the value."
+++

A value of type `any` has no shape, so rt cannot decide at compile time where its fields are or which function a call reaches. When you cannot know the type until the program runs, as with parsed JSON, use `unknown`. Inside the branch of a guard such as `typeof` or `Array.isArray`, the value has a type.

The library of TypeScript gives some values as `any`, such as the reason of a rejected promise. You can pass them around too. A guard such as `error instanceof Error` has to come before you read a member, call the value or do arithmetic with it.

Where you give such a value a type, as in `const box: Box = error`, rt asks the value what it is when the program runs. An error with the code `ERR_BAD_CAST` says that it is something else.

An `any` inside another type cannot be asked, so a `Promise<any>` does not go where a `Promise<Box>` is asked for, and neither does a list, a property or a function with an `any` in it. The same happens to an `any` where a list, a promise, a map or a property of objects is asked for, because the value does not say of what objects it is. Write the type where the value comes out, as in `(error): Box => error`.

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
