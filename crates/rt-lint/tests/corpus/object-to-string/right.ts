interface Named {
  name: string;
  toString(): string;
}
interface Point {
  x: number;
  y: number;
}
class User {
  constructor(readonly name: string) {}
  toString(): string {
    return this.name;
  }
}
class Admin extends User {
  readonly level = 1;
}
class Money {
  [Symbol.toPrimitive](): string {
    return "1.00";
  }
}
class NotFound extends Error {}
enum Color {
  Red,
  Green,
}
type Maybe<T> = T | undefined;

export function own(user: User, admin: Admin, named: Named, either: User | string): string[] {
  return [user.toString(), `${admin}`, String(named), "by " + either, `${admin.level}`];
}

export function ofTheLibrary(error: Error, missing: NotFound, date: Date, url: URL, pattern: RegExp): string[] {
  return [`${error}`, String(missing), date.toString(), "at " + url, pattern.toString()];
}

export function lists(numbers: number[], bytes: Uint8Array, pair: [string, number], points: Point[]): string[] {
  return [`${numbers}`, bytes.toString(), String(pair), `${points}`];
}

export function plain(size: number, big: bigint, yes: boolean, color: Color, key: symbol, none: Maybe<string>): string[] {
  return [`${size}`, big.toString(), String(yes), `${color}`, String(key), `${none}`, size.toString(16)];
}

export function general<T, U extends string | number>(value: T, text: U, what: unknown, some: object): string[] {
  return [String(value), `${text}`, String(what), some.toString()];
}

export function callable(make: () => Point): string {
  return String(make);
}

export function priced(money: Money): string {
  let text = `${money}`;
  text += money;
  return text;
}

export function read(point: Point): string {
  const { toString } = { toString: (at: Point): string => `${at.x}, ${at.y}` };
  return toString(point);
}
