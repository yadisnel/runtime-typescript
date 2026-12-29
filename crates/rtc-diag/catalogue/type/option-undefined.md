+++
severity = "error"
summary = "An `Option` has `undefined` as the type of its value."
help = "Return a `boolean`, or give the option the type of a value that can be told from no value."
+++

`toNullable()` and `unwrapOr(undefined)` give `undefined` for an `Option<undefined>` with a value and for `none`, so what the option says is only whether it has one.

```ts wrong
import { type Option, none } from "rt:result";

export function find(name: string): Option<undefined> {
  return none;
}
```

```ts right
import { type Option, none, some } from "rt:result";

export function find(name: string): Option<string> {
  return name === "" ? none : some(name);
}
```
