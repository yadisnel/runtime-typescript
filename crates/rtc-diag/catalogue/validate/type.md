+++
severity = "error"
summary = "A call of `rt:validate` or of `rt:json` asks for a type that no value can be checked against."
help = "Validate a type of `string`, `number`, `boolean`, `null`, literals, enums, arrays, tuples, object types and unions of them, and make the class or the function from it."
+++

`validate`, `tryValidate`, `is`, `validator` and `jsonSchema` make a validator from the type that they are given, and `json.parse`, `json.tryParse` and `json.codec` a decoder. JSON has no functions, no classes, no symbols and no `bigint`, so a type with one of them has no validator. A type with an index signature has none either, nor has a tuple with optional elements. `rt:json` reads a `decimal` because it takes the digits from the text. `validate` gets a number that `JSON.parse` has rounded, so it refuses one.

```ts wrong
import { validate } from "rt:validate";

interface Event {
  name: string;
  at: Date;
}

export function read(value: unknown): Event {
  return validate<Event>(value);
}
```

```ts right
import { type Iso8601, validate } from "rt:validate";

interface Event {
  name: string;
  at: Iso8601;
}

export function read(value: unknown): Date {
  return new Date(validate<Event>(value).at);
}
```
