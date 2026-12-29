+++
severity = "error"
summary = "A function given to `comptime` needs more memory than it has."
help = "Look for a list that grows without an end, or give it more memory with `[comptime] memory`."
+++

The functions given to `comptime` run while your program is built, in a process that can use 2 GiB, or what `memory` says
under `[comptime]` in the `rt.toml` of the project: `memory = "4GiB"`. The compiler that runs them takes a part of it.

```ts
function grow(): string[] {
  const all: string[] = [];
  while (all.length < 100) all.push(`${all.length}`);
  return all;
}
export const names = comptime(() => grow());
```
