// An abstract property has no value while the constructor of its class runs (TS2715).
abstract class Shape {
  abstract sides: number;
  abstract get label(): string;
  abstract area(): number;
  doubled = this.sides * 2;
  later = () => this.sides;
  seen: number;

  constructor(first = this.sides) {
    this.seen = this.sides + first;
    this.sides = 3;
    this.area();
    const text = this.label;
    const read = () => this.label + text;
    read();
    const { sides, label: named, area } = this;
    let count = 0;
    ({ sides: count } = this);
    count = sides + named.length;
    area;
    const inner = class {
      sides = 4;
      copy = this.sides;
    };
    new inner().copy;
  }

  total(): number {
    return this.sides;
  }
}

// A class that inherits it without a value reads nothing either; one that gives it a value does.
abstract class Regular extends Shape {
  side = this.sides;
  area(): number {
    return this.side;
  }
}
class Square extends Regular {
  sides = 4;
  label = "square";
  all = this.sides + this.label.length;
}
export const square = new Square();
