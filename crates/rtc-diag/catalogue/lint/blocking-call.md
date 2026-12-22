+++
severity = "error"
summary = "A native function that stops the core is called without `@blocking`."
help = "Write `@blocking` in the comment of the function in its declaration, and wait for its promise."
+++

Each core of the server runs all its requests on one thread. While a C function sleeps, waits for a disk or asks for a name, no other request of that core advances. With `@blocking` the call runs on a thread apart and gives a promise. The rule knows the functions of the C library that stop the thread.

```ts wrong
// src/main.ts
import { sleep } from "c:unistd";
sleep(1);
// native/libc.d.ts
declare module "c:unistd" {
  export function sleep(seconds: number): number;
}
```

```ts right
// src/main.ts
import { sleep } from "c:unistd";
await sleep(1);
// native/libc.d.ts
declare module "c:unistd" {
  /** @blocking */
  export function sleep(seconds: number): Promise<number>;
}
```
