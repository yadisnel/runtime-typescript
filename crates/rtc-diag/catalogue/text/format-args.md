+++
severity = "error"
summary = "A template of `format` does not fit the arguments of its call."
help = "Give the call an argument for each placeholder, or write `{{` and `}}` for a brace that is text."
+++

The compiler reads the template of `format` and of `formatTo` when it is a literal or a constant. `{}` takes the next argument and `{0}` takes the one at that place. `{name}` takes a field of the last argument. A placeholder without its argument would throw `ERR_FORMAT` each time the call runs. A specifier that does not exist, or one for numbers on a text, gives this error too.

```ts wrong
import { format } from "rt:text";

export function line(name: string): string {
  return format("{} has {} items", name);
}
```

```ts right
import { format } from "rt:text";

export function line(name: string, count: number): string {
  return format("{} has {} items", name, count);
}
```
