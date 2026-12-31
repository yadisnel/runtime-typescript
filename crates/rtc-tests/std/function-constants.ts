// @environment
// The `length` and the `name` of a function that a constant holds, and of the methods of an object.
class Shape {
  static of(sides: number, size = 1): Shape {
    return new Shape(sides, size);
  }
  constructor(
    readonly sides: number,
    readonly size: number,
  ) {}
  scale(by: number): number {
    return this.size * by;
  }
  area(): number {
    return this.size;
  }
}

class Square extends Shape {
  override scale(times: number): number {
    return this.size * times * 2;
  }
}

class Bag<T> {
  readonly items: T[] = [];
  put(item: T, times: number): void {
    for (let at = 0; at < times; at++) {
      this.items.push(item);
    }
  }
}

let made = 0;

function shape(): Shape {
  made += 1;
  return new Square(4, 2);
}

const add = (a: number, b: number): number => a + b;
const alias = add;
const named = function inner(a: string): string {
  return a;
};

export function run(): string {
  const { size } = new CountQueuingStrategy({ highWaterMark: 5 });
  const { scale, area: surface } = shape();
  const { of } = Shape;
  const bag = new Bag<string>();
  return [
    size.length,
    size.name,
    scale.length,
    scale.name,
    surface.length,
    surface.name,
    of.length,
    of.name,
    alias.length,
    alias.name,
    named.name,
    bag.put.length,
    shape().scale.length,
    made,
    Square.length,
    Square.name,
    Shape.length,
  ].join();
}
