+++
severity = "error"
summary = "A function given to `comptime` uses the network."
help = "Download the data to a file of the project, and read that file in the call."
+++

The functions given to `comptime` run while your program is built, on your machine or on the one of your team, and they have
no network. A package that you install cannot send your files anywhere from there, and a build does not depend on a
server that answers.

Keep the data in a file of the project, declare it in `[comptime] read` and read it with `rt:comptime`.

```ts
// rt.toml has `read = ["data/rates.json"]` under `[comptime]`.
import { readText } from "rt:comptime";
export const rates = comptime(() => readText("data/rates.json"));
```
