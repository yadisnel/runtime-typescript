class Base {
  field = () => 1;
  method(): number {
    return 2;
  }
}

class Child extends Base {
  read(): number {
    const viaMethod = super.method();
    const viaField = super.field();
    function inner(): number {
      return super.method();
    }
    const arrow = () => super.method();
    return viaMethod + viaField + inner() + arrow();
  }
}

class Named {
  constructor(public constructor: string) {}
}

abstract class Shape {
  private abstract size: number;
  private abstract area(): number;
}

function guard(): void {
  try {
    guard();
  } catch (error: string) {
    guard();
  }
}

export { Child, Named, Shape, guard };
