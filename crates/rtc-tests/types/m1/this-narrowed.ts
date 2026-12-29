// A test of `this` narrows it where the test holds, in the class that has the test too.

interface Full<T> {
  data: T;
}

export class Box<T extends string> {
  data: T | undefined;

  text(): string {
    if (this.hasData()) {
      const kept: T = this.data;
      return this.data.toLowerCase() + kept;
    }
    return this.data.toLowerCase();
  }

  hasData(): this is Full<T> {
    return this.data !== undefined;
  }
}

export class Shape {
  size = 1;

  radius(): number {
    if (this instanceof Circle) {
      const inner = (): number => this.half;
      return this.half + inner();
    }
    return this.half;
  }
}

export class Circle extends Shape {
  half = 2;
}
