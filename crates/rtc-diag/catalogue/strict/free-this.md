+++
severity = "error"
summary = "`this` is used outside a class."
help = "Pass the value as a parameter."
+++

In a plain function, `this` depends on how the function is called. rt gives `this` a meaning only inside a class: in its members and in the arrow functions they contain. An ordinary parameter says the same with a name and a type.

```ts wrong
function describe(this: { name: string }): string {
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
