// @environment
// Patterns that take the static members out of a class.
class Shape {
  static readonly unit = "cm";
  static made = 0;
  static get label(): string {
    return "shape " + this.unit;
  }
  static of(sides: number): Shape {
    Shape.made += 1;
    return new Shape(sides);
  }
  constructor(readonly sides: number) {}
}

class Square extends Shape {
  static side(size: number): number {
    return size * 4;
  }
}

function unitOf({ side }: typeof Square, size: number): number {
  return side(size);
}

function local(start: number): string {
  class Counter {
    static first = start;
    static next(by: number): number {
      return start + by;
    }
  }
  const { first, next } = Counter;
  return `${first} ${next(2)}`;
}

export function run(): string {
  const { of, unit, label: text } = Shape;
  const { of: inherited, side } = Square;
  let made = 0;
  const before = inherited(4).sides + of(3).sides;
  ({ made } = Shape);
  return [unit, text, before, made, side(2), unitOf(Square, 5), local(7), local(1)].join();
}
