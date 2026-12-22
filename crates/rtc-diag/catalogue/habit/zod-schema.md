+++
severity = "error"
summary = "A schema of zod is written."
help = "Declare the type and call `validate<T>(value)` of `rt:validate`; limits are types such as `MinLength<1>` and `Email`."
+++

In rt the type is the schema: the compiler writes the validator of `T` from its declaration. The limits that a type cannot say in TypeScript are types of `rt:validate` joined to it.

```ts wrong
import { z } from "zod";
export const User = z.object({ name: z.string().min(1) });
```

```ts right
import { type MinLength, validate } from "rt:validate";
interface User {
  name: string & MinLength<1>;
}
export const read = (value: unknown): User => validate<User>(value);
```
