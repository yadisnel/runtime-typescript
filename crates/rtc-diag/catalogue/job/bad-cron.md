+++
severity = "error"
summary = "The text given to `schedule` is not a cron schedule."
help = "Write five fields: minute, hour, day of the month, month and day of the week, as in `0 3 * * *`."
+++

The compiler reads the schedules that it knows, so a wrong one is an error before the program runs. A field takes `*`, a number, a range (`1-5`), a step (`*/15`) and lists of them (`0,30`). Months and days of the week have names too (`JAN`, `MON`), and `@hourly`, `@daily`, `@weekly` and `@monthly` stand for their schedules. A schedule that comes from outside throws `RangeError` with code `ERR_BAD_CRON`.

```ts wrong
import { schedule } from "rt:http";

schedule("clean", "0 25 * * *", async () => {});
```

```ts right
import { schedule } from "rt:http";

schedule("clean", "0 3 * * *", async () => {}, { timezone: "Europe/Madrid" });
```
