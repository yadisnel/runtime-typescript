abstract class Base {
  get size(): number {
    return 1;
  }
  set size(value: number) {
    this.store(value);
  }
  label = "a";
  static shared = 1;
  store(value: number): void {
    console.log(value);
  }
  abstract draw(): void;
  hide?(): void;
  static make(): number {
    return 1;
  }
}
abstract class Side extends Base {
  override get size(): number {
    return 2;
  }
  set size(value: number) {
    console.log(value);
  }
  static label = "static";
  shared = 2;
  static shared = 3;
  abstract draw(): void;
}
class Drawn extends Side {
  constructor() {
    if (Math.random() > 0.5) {
      super();
    } else {
      super();
    }
  }
  draw(): void {}
}
class Late extends Side {
  constructor() {
    const call = () => 1;
    console.log(call());
  }
  draw(): void {}
}
class Numbered {
  1: number;
  "two": string;
  three: string;
}
class Untyped {
  constructor(
    private first,
    readonly second = 2,
    ...rest
  ) {
    console.log(this.first, second, rest);
  }
}
function one(): void;
function other(): void {}
function alone(): void;
const spread = (first: number, .../* the others */rest) => rest.length + first;
export { Drawn, Late, Numbered, Untyped, other, spread };
