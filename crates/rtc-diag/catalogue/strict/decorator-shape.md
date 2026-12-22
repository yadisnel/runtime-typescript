+++
severity = "error"
summary = "A class decorator returns a class with other fields."
help = "Return the class it receives, and declare the fields in the class."
+++

The class compiles with the fields it declares. A decorator may run code when the class is defined. It cannot replace the class with one of another shape.

```ts wrong
function withId<T extends new (...args: never[]) => object>(target: T, _context: ClassDecoratorContext<T>) {
  return class extends target {
    id = 1;
  };
}
@withId
class User {
  name = "ada";
}
export { User };
```

```ts right
function logged<T extends new (...args: never[]) => object>(target: T, _context: ClassDecoratorContext<T>): T {
  console.log("defined");
  return target;
}
@logged
class User {
  id = 1;
  name = "ada";
}
export { User };
```
