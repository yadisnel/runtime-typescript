+++
severity = "error"
summary = "A field has no value when the constructor ends."
help = "Give it a value where you declare it, or in the constructor."
+++

If the field may be empty at first, say so in its type, as in `name?: string`.

```ts wrong
class User {
  name: string;
}
export { User };
```

```ts right
class User {
  name = "";
}
export { User };
```
