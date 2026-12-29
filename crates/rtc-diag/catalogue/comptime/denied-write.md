+++
severity = "error"
summary = "A function given to `comptime` changes a file."
help = "Return the data from the call, and write the file when your program runs."
+++

The functions given to `comptime` run while your program is built. They cannot write files. A build
that leaves files behind would give another result the next time.

Their result goes in the executable, so return what you wanted to write.

```ts
export const table = comptime(() => [1, 2, 3].join(" "));
```
