+++
severity = "warning"
summary = "The program uses an experimental module."
help = "Read the README.md of the module for its state, and pin the version of rt while you use it."
+++

A module that starts with `rtx:` ships with rt so that you can try it. Its functions can change in any version, and a
module that does not reach the criteria of its page leaves rt after two minor versions. The warning says it once per
module, at its first import.

```ts
import { thing } from "rtx:thing";
```
