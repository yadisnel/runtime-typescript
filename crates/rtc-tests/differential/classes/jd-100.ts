// divergence: JD-100
// A class decorator that returns another class.

type Made = new () => Point;

function same(value: Made, _context: ClassDecoratorContext): Made {
  return value;
}

function other(_value: Made, _context: ClassDecoratorContext): Made {
  return class extends Point {
    override name(): string {
      return "other";
    }
  };
}

class Point {
  name(): string {
    return "point";
  }
}

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? error.name : "no error";
  }
}

function kept(): string {
  @same
  class Kept extends Point {}
  return new Kept().name();
}

function replaced(): string {
  @other
  class Replaced extends Point {}
  return new Replaced().name();
}

export function run(): string {
  return `${told(kept)} ${told(replaced)}`;
}

console.log(run());
