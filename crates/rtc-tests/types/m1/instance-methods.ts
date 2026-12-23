// The [Symbol.hasInstance] of the right side of an instanceof: what it takes, what it returns and what it tells.
class Even {
  static [Symbol.hasInstance](value: unknown): value is number {
    return typeof value === "number" && value % 2 === 0;
  }
}
class OnlyText {
  static [Symbol.hasInstance](value: string): boolean {
    return value.length > 0;
  }
}
class Wrong {
  static [Symbol.hasInstance](value: unknown): number {
    return 1;
  }
}
class Loose {
  own = 1;
  static [Symbol.hasInstance](value: unknown): boolean {
    return true;
  }
}
const holder = { [Symbol.hasInstance](value: unknown): value is string { return typeof value === "string"; } };
export function f(value: number | string | Date, any: unknown): void {
  if (value instanceof Even) {
    const n: number = value;
    const s: string = value;
  } else {
    const n: number = value;
  }
  if (value instanceof OnlyText) {
  }
  if (any instanceof Wrong) {
  }
  if (any instanceof Loose) {
    any.own;
  }
  if (any instanceof holder) {
    any.length;
  }
  const three = 3;
  three instanceof Even;
}
