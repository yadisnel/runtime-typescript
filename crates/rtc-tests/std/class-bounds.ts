// A type parameter that extends the type of a class: its value is that class when nothing else extends it.
class Shape {
  static sides = 1;
  static readonly unit = "cm";
  static of(sides: number): string {
    return `${sides} ${this.unit}`;
  }
}

function read<T extends typeof Shape>(shape: T): string {
  return shape.unit + shape.of(3);
}

function maybe<T extends typeof Shape>(shape: T | undefined): number {
  return shape === undefined ? 0 : shape.sides;
}

function through<T extends typeof Shape, K extends T>(shape: K): string {
  const { sides, unit } = shape;
  return shape.of(sides) + unit;
}

function write<T extends typeof Shape>(shape: T): void {
  shape.sides += 5;
}

class Holder<T extends typeof Shape> {
  constructor(readonly of: T) {}
}

export function run(): string {
  const parts = [read(Shape), maybe(Shape), maybe(undefined), through(Shape)];
  write(Shape);
  return [...parts, Shape.sides, new Holder(Shape).of === Shape].join();
}
