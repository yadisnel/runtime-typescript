+++
severity = "error"
summary = "`this` is used where nothing says what it is."
help = "Pass the value as a parameter."
+++

In a plain function, `this` depends on how the function is called. rt gives `this` a meaning in the members of a class, in a function that declares its type as `this: T` and in the arrow functions inside them. An ordinary parameter says the same with a name and a type.

```ts wrong
function describe(): string {
  return this.name;
}
export { describe };
```

```ts right
function describe(item: { name: string }): string {
  return item.name;
}
export { describe };
```
