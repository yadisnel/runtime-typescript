// `new.target` is of a constructor and of a function that is no method, with their parameters and the arrows inside.
class Shape {
  readonly made = new.target === Shape;
  readonly late = (): unknown => new.target;
  static own: number = new.target;
  static {
    console.log(new.target);
  }
  readonly inner = class {
    constructor() {
      console.log(new.target);
    }
  };
  constructor(readonly name = new.target.name) {
    const again = (): string => new.target.name;
    console.log(again());
  }
  get kind(): unknown {
    return new.target;
  }
  scale(by: unknown = new.target): unknown {
    return () => [by, new.target];
  }
}
function named(by = new.target): unknown {
  class Inner {
    [String(new.target)](): unknown {
      return function () {
        return new.target;
      };
    }
  }
  const literal = { of: new.target, read: () => new.target, get: function (): unknown { return new.target; } };
  const method = {
    make(): unknown {
      return new.target;
    },
  };
  return [by, Inner, literal, method];
}
class Outer {
  [String(new.target)](): void {}
}
export { Outer, Shape, named };
