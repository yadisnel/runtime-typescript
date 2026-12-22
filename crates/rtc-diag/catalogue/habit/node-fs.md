+++
severity = "error"
summary = "The module `fs` of Node is imported."
help = "Use `rt:fs`: `readText`, `writeText`, `readFile`, `writeFile`, `readDir`."
+++

The functions of `rt:fs` return promises, so a file is read with `await` and no function blocks the core. `readText` gives a string and `readFile` gives `Bytes`.

```ts wrong
import { readFileSync } from "node:fs";
export const text: string = readFileSync("notes.txt", "utf8");
```

```ts right
import { readText } from "rt:fs";
export const text: string = await readText("notes.txt");
```
