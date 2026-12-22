+++
severity = "error"
summary = "Nobody waits for a promise."
help = "Write `await` before it, return it, keep it, or give it to `ctx.waitUntil`."
+++

When nobody waits for a promise, your code goes on before the work ends. If the work fails, its error is lost. In a request handler, `ctx.waitUntil` keeps the work alive after the response. `rt fix` writes the `await` where the function is `async`.

```ts wrong
async function save(): Promise<void> {}
export async function run(): Promise<void> {
  save();
}
```

```ts right
async function save(): Promise<void> {}
export async function run(): Promise<void> {
  await save();
}
```
