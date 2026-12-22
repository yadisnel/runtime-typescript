+++
severity = "error"
summary = "`delete` takes a field away from an object."
help = "Declare the field as `name?: T | undefined` and set it to `undefined`."
+++

An object keeps the fields its type declares for as long as it lives. To say that a value is gone, make the field optional and store `undefined` in it. If entries come and go by name, use a map, which has a `delete` method.

```ts wrong
interface Session {
  user: string;
  token?: string;
}
const session: Session = { user: "ada", token: "t" };
delete session.token;
export { session };
```

```ts right
interface Session {
  user: string;
  token?: string | undefined;
}
const session: Session = { user: "ada", token: "t" };
session.token = undefined;
export { session };
```
