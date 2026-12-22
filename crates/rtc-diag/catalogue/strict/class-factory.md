+++
severity = "error"
summary = "A function returns a class."
help = "Declare the class, and use composition or type parameters for what varies."
+++

Each call would make a new class while the program runs. rt compiles the methods and the fields of every class beforehand. Mixins are the same case. A class with a type parameter, or one that holds the varying part in a field, covers most uses.

```ts wrong
function makeCounter() {
  return class {
    count = 0;
  };
}
export const Counter = makeCounter();
```

```ts right
class Counter {
  count = 0;
}
export { Counter };
```
