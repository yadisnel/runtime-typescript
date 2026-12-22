+++
severity = "error"
summary = "Something that is not an `Error` is thrown."
help = "Throw `new Error(message)`, or an instance of a class that extends it."
+++

An error carries its message and where it happened. A string or a number carries neither. The code that catches it cannot tell what it got.

```ts wrong
function fail(): never {
  throw "failed";
}
export { fail };
```

```ts right
function fail(): never {
  throw new Error("failed");
}
export { fail };
```
