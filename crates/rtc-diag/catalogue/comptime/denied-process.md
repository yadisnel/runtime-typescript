+++
severity = "error"
summary = "A function given to `comptime` starts a process."
help = "Run the tool before the build, and read the file that it writes."
+++

The functions given to `comptime` run while your program is built. They cannot start other programs. What a program does
depends on the machine that has it, so the build would not be the same on another one.

Run the tool yourself, keep what it writes in the project and read that file in the call.

```ts
// rt.toml has `read = ["version.txt"]` under `[comptime]`.
import { readText } from "rt:comptime";
export const version = comptime(() => readText("version.txt").trim());
```
