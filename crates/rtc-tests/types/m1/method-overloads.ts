// The overloads of a method, each against its implementation; a protected member a subclass declares again; and the
// default of a type parameter that names one of the class.
class Text {
  part(at: number): string;
  part(at: number, end: number): string[];
  part<U>(at: string, ...rest: U[]): U;
  part(at: number | string, ...rest: unknown[]): unknown {
    return `${at}${rest.length}`;
  }

  static make(size: number): Text;
  static make(size: string, twice: boolean): number;
  static make(size: number | string, twice?: boolean): Text | number {
    return twice === undefined && typeof size === "number" ? new Text() : 1;
  }

  wrong(at: number): string;
  wrong(at: boolean): string;
  wrong(at: number): string {
    return `${at}`;
  }

  returns(at: number): string;
  returns(at: string): number;
  returns(at: number | string): number {
    return Number(at);
  }
}

function first(x: number): number;
function first<U>(x: number, y: U): U;
function first<U>(x: number, ...y: U[]): U | number {
  const [one] = y;
  return one === undefined ? x : one;
}

abstract class Base<T> {
  constructor(readonly value: T) {}
  protected abstract same(): this;
  protected kept(): number {
    return 1;
  }
  fold<U = T>(step: (last: U, value: T) => U, ...first: U[]): U[] {
    return first.map((last) => step(last, this.value));
  }
}

class Again extends Base<number> {
  protected same(): this {
    return this;
  }
}

class Opened extends Base<number> {
  same(): this {
    return this;
  }
  override kept(): number {
    return 2;
  }
}

class Other {
  readonly value = 1;
  same(): this {
    return this;
  }
  kept(): number {
    return 3;
  }
  fold(): never[] {
    return [];
  }
}

declare const again: Again;
const text = new Text();
export const good: string = text.part(1);
export const list: string[] = text.part(1, 2);
export const open: boolean = text.part("a", true, false);
export const bad: number = text.part(1);
export const none = text.part(true);
export const made: Text = Text.make(1);
export const count: number = Text.make("a", true);
export const lost = Text.make("a");
export const one: string = first(1, "a");
export const bases: Base<number>[] = [again, new Opened(1)];
export const wide: Base<number | string> = again;
export const foreign: Base<number> = new Other();
export const sums: number[] = again.fold((last, value) => last + value);
export const texts: string[] = again.fold((last, value) => `${last}${value}`, "a");
export const wrongly: string[] = again.fold((last, value) => last + value);
