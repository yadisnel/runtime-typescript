+++
severity = "error"
summary = "The body of a response is given the type `any`."
help = "Check the body against its type: `validate<User>(await response.json())`, with `validate` of `rt:validate`."
+++

What another server sends may not have the shape the program expects. `validate` checks it when it arrives and gives a value of the type, or fails with the fields that are wrong.

```ts wrong
export async function name(response: Response): Promise<string> {
  const data: any = await response.json();
  return data.name;
}
```

```ts right
import { validate } from "rt:validate";
interface User {
  name: string;
}
export async function name(response: Response): Promise<string> {
  return validate<User>(await response.json()).name;
}
```
