+++
severity = "error"
summary = "A readonly value is changed."
help = "Make a new value with the change, or remove `readonly` if the value may change."
+++

Constants declared with `const`, fields marked `readonly` and the elements of a readonly array keep the value they were given.

```ts wrong
const user: { readonly name: string } = { name: "ada" };
user.name = "eva";
export { user };
```

```ts right
const user: { readonly name: string } = { name: "ada" };
const renamed = { ...user, name: "eva" };
export { renamed };
```
