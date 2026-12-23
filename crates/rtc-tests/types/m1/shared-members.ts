// A union has a hidden property only when its members share the declaration; the end of a getter typed by its setter;
// a mapped type over a parameter needs a value; the parameters of a class in what it extends; hidden computed keys.
class Left {
  protected part = 0;
  open = 1;
}
class Right {
  protected part = 0;
  open = "";
}
class Leftmost extends Left {}
export type Apart = (Left | Right)["part"];
export type Shared = (Left | Leftmost)["part"];
export type Mixed = (Left | (Left & Leftmost))["part"];
export type Open = (Left | Right)["open"];

export class Meter {
  get level() {
    if (Math.random() > 0.5) {
      return 0;
    }
  }
  set level(value: number) {
    value;
  }
  get #inner() {
    if (Math.random() > 0.5) {
      return 0;
    }
  }
  set #inner(value: number) {
    this.#inner;
    value;
  }
}

type Fixed<T> = { readonly [K in keyof T]: T[K] };
export class Holder<T extends { size?: number }> {
  held: Fixed<T>;
  given: Fixed<T> | undefined;
}

declare function base<T>(): new () => { held: T | undefined };
export class Own<T> extends base<T>() {
  own: T | undefined = undefined;
}
export class Fine<T> extends base<string>() {
  own: T | undefined = undefined;
}

class Closed {
  private secret = 1;
  read(): number {
    return this.secret;
  }
}
const secret = "secret";
const { [secret]: taken } = new Closed();
const { ["secret"]: literal } = new Closed();
export const all = [taken, literal];
