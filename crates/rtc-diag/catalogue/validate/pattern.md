+++
severity = "error"
summary = "The text of a `Pattern` is not a regular expression."
help = "Write the pattern as in a regular expression with the flag `u`, with each `\\` twice, since it is inside a string."
+++

The compiler makes the automaton of each `Pattern` of `rt:validate`. The pattern has the syntax of a regular expression of JavaScript with the flag `u`, which refuses an escape that means nothing.

```ts wrong
import { type Pattern, validate } from "rt:validate";

export function plate(value: unknown): string {
  return validate<string & Pattern<"^[0-9{4}$">>(value);
}
```

```ts right
import { type Pattern, validate } from "rt:validate";

export function plate(value: unknown): string {
  return validate<string & Pattern<"^[0-9]{4}$">>(value);
}
```
