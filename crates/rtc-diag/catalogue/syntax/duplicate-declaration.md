+++
severity = "error"
summary = "A class has more than one constructor."
help = "Keep one constructor, and give it optional parameters."
+++

A class has a single constructor. To create objects in several ways, declare optional parameters, or write static methods that call the constructor. Two variables with one name are `type::duplicate`.

```ts wrong
class Point {
  constructor(readonly x: number) {}
  constructor() {}
}
export { Point };
```

```ts right
class Point {
  constructor(readonly x = 0) {}
}
export { Point };
```
