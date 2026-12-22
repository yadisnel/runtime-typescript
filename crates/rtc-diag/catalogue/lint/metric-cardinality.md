+++
severity = "warning"
summary = "A label of a metric takes its value from the request."
help = "Use a label with few values, such as the route or the kind of result, and write the value in the log."
+++

The server keeps a series for each value of a label. A label with the id of the person makes one series per person. The memory of the server grows with them, as does the bill of your metrics.

```ts wrong
import type { Ctx } from "rt:http";
import { counter } from "rt:metrics";
const visits = counter("visits", "Visits.", { labels: ["user"] });
export function visit(ctx: Ctx): void {
  visits.inc(1, { user: ctx.params.id });
}
```

```ts right
import { counter } from "rt:metrics";
const visits = counter("visits", "Visits.", { labels: ["page"] });
export function visit(): void {
  visits.inc(1, { page: "home" });
}
```
