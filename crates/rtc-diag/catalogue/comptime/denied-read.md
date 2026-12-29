+++
severity = "error"
summary = "A function given to `comptime` reads a file that the project does not declare."
help = "Add the path to `[comptime] read` in the `rt.toml` of the code that has the call."
+++

The functions given to `comptime` run while your program is built. They can read only the files that `[comptime] read`
declares in `rt.toml`, with paths that start at the folder of that file. A package that you install declares its own
files, inside its own folder.

Patterns take `*` for part of a name and `**` for any number of folders: `read = ["content/**/*.md"]`. Neither of them
matches a name that starts with a dot.

```ts
// rt.toml has `read = ["content/**"]` under `[comptime]`.
import { readText } from "rt:comptime";
export const intro = comptime(() => readText("content/intro.md"));
```
