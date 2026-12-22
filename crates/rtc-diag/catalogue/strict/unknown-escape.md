+++
severity = "error"
summary = "A generic class or function is used with `unknown` as its type and gives the value back."
help = "Narrow the value first, and use the type you checked."
+++

rt compiles a copy of a generic for each type it is used with, so each copy knows how its values are stored. `unknown` would give a copy that knows nothing about them.

```ts wrong
class Cell<T> {
  constructor(readonly value: T) {}
}
const cell = new Cell<unknown>(JSON.parse("1"));
export { cell };
```

```ts right
class Cell<T> {
  constructor(readonly value: T) {}
}
const raw: unknown = JSON.parse("1");
const cell = new Cell<number>(typeof raw === "number" ? raw : 0);
export { cell };
```
