+++
severity = "error"
summary = "A function given to `comptime` asks for something that changes from one build to another."
help = "Ask for it when the program runs, or write its value in the source."
+++

Two builds of the same code give the same executable, so that anybody can check one. A function given to `comptime`
and a page that the build makes have no random bytes, no path of the folder of the project and none of what the system
says of a file, as its dates. `Math.random` gives the same numbers in every build.

A key or a token made in a build would also be in the executable, where whoever has it can read it. Make it when the
program starts.

```ts
import { random } from "rt:crypto";
export const instance = random.uuid();
```
