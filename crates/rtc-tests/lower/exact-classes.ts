// A method of a constant made with `new` is called without asking the object for its class; a variable that changes asks.
class Shape {
  side = 2;

  area(): number {
    return this.side * this.side;
  }
}

class Tall extends Shape {
  override area(): number {
    return this.side * 10;
  }
}

function constant(): number {
  const shape = new Shape();
  shape.side = 3;
  return shape.area() + shape.side;
}

function changing(): number {
  let shape = new Shape();
  shape = new Tall();
  return shape.area();
}

export function run(): string {
  return `${constant()} ${changing()}`;
}
