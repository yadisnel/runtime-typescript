+++
severity = "error"
summary = "The text given to `Duration.parse` is not a duration."
help = "Write numbers with their units from the greatest to the smallest, as in `1h30m` or `250ms`, or a duration of ISO 8601, as in `PT1H30M`."
+++

The units are `d`, `h`, `m`, `s`, `ms`, `us` and `ns`, without spaces. Only the last number may have decimals. The compiler reads a text that it knows, so a wrong one is an error before the program runs. One that comes from outside throws `SyntaxError` with code `ERR_TIME_PARSE`.

```ts wrong
import { Duration } from "rt:time";

export function timeout(): Duration {
  return Duration.parse("10 minutes");
}
```

```ts right
import { Duration } from "rt:time";

export function timeout(): Duration {
  return Duration.parse("10m");
}
```
