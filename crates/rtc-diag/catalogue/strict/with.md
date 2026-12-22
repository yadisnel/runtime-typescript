+++
severity = "error"
summary = "The `with` statement changes what a name refers to."
help = "Name the object in each read."
+++

Inside `with`, a name can be a variable or a field of the object. Which one depends on the value. TypeScript modules refuse it too. Write the object's name before each field, or take the fields you need with destructuring.

```ts wrong
with (Math) {
  console.log(max(1, 2));
}
```

```ts right
console.log(Math.max(1, 2));
```
