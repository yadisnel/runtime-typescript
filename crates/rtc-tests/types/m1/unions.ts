interface Circle {
  kind: "circle";
  radius: number;
}
interface Square {
  kind: "square";
  side: number;
}
type Shape = Circle | Square;
function area(shape: Shape): number {
  if (shape.kind === "circle") {
    return shape.radius * shape.radius;
  }
  return shape.side * shape.radius;
}
function perimeter(shape: Shape): number {
  switch (shape.kind) {
    case "circle":
      return 2 * shape.radius;
    case "square":
      return 4 * shape.side;
  }
}
function name(shape: Shape): string {
  switch (shape.kind) {
    case "circle":
      return "circle";
    default: {
      const rest: never = shape;
      return rest;
    }
  }
}
type Named = { name: string };
type Aged = { age: number };
type Person = Named & Aged;
const person: Person = { name: "ada" };
const full: Person = { name: "ada", age: 36 };
const years: string = full.age;
function describe(value: string | number | boolean): string {
  if (typeof value === "string") {
    return value;
  }
  if (typeof value === "number") {
    return value.toFixed(1);
  }
  return value.length;
}
const shapes: Shape[] = [{ kind: "circle", radius: 1 }, { kind: "triangle", side: 2 }];
export { area, perimeter, name, person, full, years, describe, shapes };
