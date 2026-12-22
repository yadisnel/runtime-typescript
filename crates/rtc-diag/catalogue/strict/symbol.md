+++
severity = "error"
summary = "A symbol made while the program runs is used as a key."
help = "Use a string literal key, or a private field `#name`."
+++

rt knows the well-known symbols, such as `Symbol.iterator`, and constants declared with the type `unique symbol`. Any other symbol is a key that no type declares. To keep a field out of reach of other code, use a `#private` field.

```ts wrong
const secret = Symbol("secret");
export { secret };
```

```ts right
const secret: unique symbol = Symbol("secret");
export { secret };
```
