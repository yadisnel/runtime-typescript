// A method that few functions implement is called by its name, and one that many do by its slot.

const STEPS = 3;

abstract class Reader {
  #at = 0;

  protected abstract read(place: number): number;

  next(): { value: number; done: boolean } {
    if (this.#at >= STEPS) {
      return { value: 0, done: true };
    }
    this.#at += 1;
    return { value: this.read(this.#at), done: false };
  }
}

class Doubled extends Reader {
  protected override read(place: number): number {
    return place * 2;
  }
}

abstract class Shape {
  abstract area(): number;

  name(): string {
    return "shape";
  }
}

class Square extends Shape {
  constructor(readonly side: number) {
    super();
  }

  override area(): number {
    return this.side * this.side;
  }
}

class Strip extends Shape {
  constructor(readonly length: number) {
    super();
  }

  override area(): number {
    return this.length;
  }

  override name(): string {
    return "strip";
  }
}

/** It takes its area from `Square`. */
class Tile extends Square {
  override name(): string {
    return "tile";
  }
}

abstract class Animal {
  abstract legs(): number;
}

class Bird extends Animal {
  override legs(): number {
    return 2;
  }
}

class Cat extends Animal {
  override legs(): number {
    return 4;
  }
}

class Ant extends Animal {
  override legs(): number {
    return 6;
  }
}

class Spider extends Animal {
  override legs(): number {
    return 8;
  }
}

function total(reader: Reader): number {
  let sum = 0;
  for (let step = reader.next(); !step.done; step = reader.next()) {
    sum += step.value;
  }
  return sum;
}

function told(shape: Shape): string {
  return `${shape.name()} ${shape.area()}`;
}

function counted(animals: readonly Animal[]): number {
  let sum = 0;
  for (const animal of animals) {
    sum += animal.legs();
  }
  return sum;
}

export function run(): string {
  const shapes = [new Square(3), new Strip(4), new Tile(5)].map(told).join(", ");
  const legs = counted([new Bird(), new Cat(), new Ant(), new Spider()]);
  return `${total(new Doubled())}; ${shapes}; ${legs}`;
}
