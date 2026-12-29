+++
severity = "error"
summary = "A function given to `comptime` did not end in the time that it has."
help = "Look for a loop without an end, or give it more time with `[comptime] timeout`."
+++

The functions given to `comptime` run while your program is built. The build waits 30 seconds for those of a package, or what
`timeout` says under `[comptime]` in the `rt.toml` of the project. With `timeout = "2m"` it waits two minutes.

The result stays in the cache, so a function that takes long runs again only when its code or its files change.

```ts
function search(): number {
  let n = 1;
  while (n < 1000) n *= 2;
  return n;
}
export const found = comptime(() => search());
```
