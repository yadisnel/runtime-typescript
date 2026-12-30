+++
severity = "error"
summary = "The build cannot read which file a call of `asset` names."
help = "Write the path in the call, from the folder `assets/`: `asset(\"robots.txt\")`."
+++

The build puts in the program only the files that it uses, so it has to know them while it compiles. The path has no `.` and no `..`, and begins inside `assets/`.

```ts wrong
import { asset } from "rt:ui";

const name = "robots.txt";
export const robots = asset(name).url;
// assets/robots.txt
User-agent: *
```

```ts right
import { asset } from "rt:ui";

export const robots = asset("robots.txt").url;
// assets/robots.txt
User-agent: *
```
