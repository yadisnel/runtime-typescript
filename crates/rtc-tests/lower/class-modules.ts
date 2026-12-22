// @filename: shapes.ts
export abstract class Shape {
  abstract area(): number;
  scaled(by: number): number {
    return this.area() * by;
  }
}

export class Square extends Shape {
  constructor(readonly side: number) {
    super();
  }

  area(): number {
    return this.side ** 2;
  }
}
// @filename: main.ts
import { Shape, Square } from "./shapes";

class Circle extends Shape {
  radius: number;

  constructor(radius: number) {
    super();
    this.radius = radius;
  }

  area(): number {
    return 3 * this.radius ** 2;
  }
}

class Unit extends Square {
  constructor() {
    super(1);
  }

  override area(): number {
    return super.area() + 100;
  }
}

function total(shapes: Shape[]): number {
  let sum = 0;
  for (const shape of shapes) {
    sum += shape.area();
  }
  return sum;
}

export function run(): string {
  const shapes = [new Square(3), new Circle(2), new Unit()];
  return `${total(shapes)} ${new Unit().scaled(2)} ${shapes[2] instanceof Square} ${shapes[1] instanceof Square}`;
}
