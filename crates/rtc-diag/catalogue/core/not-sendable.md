+++
severity = "error"
summary = "Something that goes to another core cannot be copied."
help = "Send the data that the function needs, and make the rest on the other core. A variable at the top level of a module is not sent: each core has its own."
+++

Each core has its own memory. `submitTo` and `mapCores` copy to the other core the variables that your function uses.
They also copy its result back. A channel copies its messages. There is no copy of a function, a promise, a symbol, a value of type
`unknown` or `object`, or an object that has one of them. The locks and the queues of `rt:sync` work on one core only.

Write the function in the call, or give the name of one that is declared at the top level of a module: then the compiler
knows what it uses.

```ts wrong
import { submitTo } from "rt:core";
import { AsyncLock } from "rt:sync";

export async function add(total: number): Promise<number> {
  const lock = new AsyncLock();
  return submitTo(1, () => lock.withLock(async () => total + 1));
}
```

```ts right
import { submitTo } from "rt:core";
import { AsyncLock } from "rt:sync";

const lock = new AsyncLock();

export async function add(total: number): Promise<number> {
  return submitTo(1, () => lock.withLock(async () => total + 1));
}
```
