+++
severity = "error"
summary = "The text given as a time zone is not the name of one."
help = "Write a name of the IANA database, as in `Europe/Madrid` or `UTC`."
+++

The compiler reads the zones that it knows, those of the brackets of a text given to `ZonedDateTime.parse` too, so a wrong one is an error before the program runs. Names are written as in the database, with their capital letters. A name that comes from outside throws `RangeError` with code `ERR_TZ_UNKNOWN`.

```ts wrong
import { Timestamp, type ZonedDateTime } from "rt:time";

export function local(at: Timestamp): ZonedDateTime {
  return at.toZoned("Europe/Madird");
}
```

```ts right
import { Timestamp, type ZonedDateTime } from "rt:time";

export function local(at: Timestamp): ZonedDateTime {
  return at.toZoned("Europe/Madrid");
}
```
