+++
severity = "error"
summary = "An abstract class is created, or a subclass leaves an abstract member without code."
help = "Create a subclass, and write every abstract member in it."
+++

An abstract class describes what its subclasses have in common. Its abstract members have no code of their own.

```ts wrong
abstract class Shape {
  abstract area(): number;
}
export const shape = new Shape();
```

```ts right
abstract class Shape {
  abstract area(): number;
}
class Square extends Shape {
  area(): number {
    return 4;
  }
}
export const shape = new Square();
```
