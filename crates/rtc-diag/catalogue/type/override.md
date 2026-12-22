+++
severity = "error"
summary = "A member replaces one of the base class without `override`, or says `override` and replaces none."
help = "Add `override`, or remove it when the base has no such member."
+++

With the word written, a rename in the base class shows up as an error in the subclasses that relied on it.

```ts wrong
class Base {
  run(): void {}
}
class Job extends Base {
  run(): void {}
}
export { Job };
```

```ts right
class Base {
  run(): void {}
}
class Job extends Base {
  override run(): void {}
}
export { Job };
```
