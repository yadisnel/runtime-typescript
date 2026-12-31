+++
severity = "error"
summary = "A static member is read of a value that may hold several classes, or a class goes where an object is asked for."
help = "Name the class, `Circle.sides`, or give the code what it needs in an object: `{ sides: Circle.sides }`."
+++

The static members of a class are variables and functions of its module, and rt chooses them when it compiles. The name of a class says which one it is. A parameter or a constant of type `typeof Shape` may hold any class that extends `Shape`, so it says it only when no class does. An object with the values, or a function that gives them, does the same work.

A class is no such object either: `const o: { sides: number } = Shape` does not compile, nor does `Shape` for a type parameter that extends `{ sides: number }`.

```ts wrong
class Shape {
  static sides = 0;
}
class Square extends Shape {
  static override sides = 4;
}
function sidesOf(shape: typeof Shape): number {
  return shape.sides;
}
console.log(sidesOf(Square));
```

```ts right
class Shape {
  static sides = 0;
}
class Square extends Shape {
  static override sides = 4;
}
function sidesOf(shape: { sides: number }): number {
  return shape.sides;
}
console.log(sidesOf({ sides: Square.sides }));
```
