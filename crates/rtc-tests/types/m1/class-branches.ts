class Overloads {
  constructor(a: number);
  constructor(a: number, b?: string) {}
  make(): void;
  static make(): void;
  make(): void {}
  static make(): void {}
}
class MissingConstructor {
  constructor(a: number);
}
declare class Ambient {
  run(): void;
  get value(): number;
}
const dynamicKey = "k" + "1";
class Setters {
  set pair({ a }: { a: number }) {}
  set [dynamicKey](value) {}
}
class Repeated {
  a = 1;
  a = 2;
  a = 3;
  static a = 4;
}
class Order {
  early?: number;
  late = this.early;
  read = this["late"];
}
abstract class Fields<T> {
  generic: T;
  unknownField: unknown;
  maybe: string | undefined;
  missingType: Missing;
  declare declared: number;
  abstract shape: number;
  optional?: number;
}
class Base {
  protected guarded = 1;
  private hidden = 2;
}
class Child extends Base {
  constructor(override readonly guarded: number) {
    super();
  }
  peek(other: Base): number {
    return other.guarded + other.hidden;
  }
}
class Floating extends Unknown {
  run(): number {
    return super.run();
  }
}
const computedOne = 1;
class Computed {
  [computedOne + 1]: number = 1;
}
class Assigns {
  a: number;
  b: number;
  constructor(other: Assigns) {
    [this.a] = [1];
    other.b = 2;
    this.b = 3;
  }
}
class Returns {
  get choice(): number {
    if (computedOne > 0) {
      return 1;
    } else {
      return 2;
    }
  }
  get guarded(): number {
    try {
      throw new Error("no");
    } catch {
      return 3;
    }
  }
}
export { Overloads, MissingConstructor, Ambient, Setters, Repeated, Order, Fields, Child, Floating, Computed, Assigns, Returns };
