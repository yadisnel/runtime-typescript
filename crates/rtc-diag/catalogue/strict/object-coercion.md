+++
severity = "error"
summary = "An object is used where a string or a number is needed."
help = "Read the field you want, or give the class a `toString` method."
+++

JavaScript would turn the object into `[object Object]` or `NaN`. rt converts an object to a string only when its class has a `toString` method. It never computes with an object.

```ts wrong
class User {
  constructor(readonly name: string) {}
}
const user = new User("ada");
export const text = `hello ${user}`;
```

```ts right
class User {
  constructor(readonly name: string) {}
}
const user = new User("ada");
export const text = `hello ${user.name}`;
```
