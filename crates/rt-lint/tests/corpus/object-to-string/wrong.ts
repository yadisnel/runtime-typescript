interface Point {
  x: number;
  y: number;
}
class Bytes {
  constructor(readonly length: number) {}
}
class Tagged {
  readonly [Symbol.toStringTag] = "Tagged";
}
class Money {
  [Symbol.toPrimitive](): string {
    return "1.00";
  }
}
class Box<T> {
  constructor(readonly value: T) {}
}
type Maybe<T> = T | undefined;
type Found<T> = Maybe<T> | null;

export function called(bytes: Bytes, point: Point, tagged: Tagged, money: Money): string[] {
  return [
    bytes.toString(), // finds lint::object-to-string
    point.toString(), // finds lint::object-to-string
    (point).toString(), // finds lint::object-to-string
    tagged.toString(), // finds lint::object-to-string
    money.toString(), // finds lint::object-to-string
  ];
}

export function chained(found: { value: Bytes } | null, point: Point | undefined): (string | undefined)[] {
  return [
    found?.value.toString(), // finds lint::object-to-string
    point?.toString(), // finds lint::object-to-string
  ];
}

export function converted(point: Point, either: Bytes | string, box: Box<number>): string[] {
  return [
    `at ${point}`, // finds lint::object-to-string
    String(point), // finds lint::object-to-string
    "at " + point, // finds lint::object-to-string
    point + " is the place", // finds lint::object-to-string
    `${either}`, // finds lint::object-to-string
    String(either), // finds lint::object-to-string
    `${box}`, // finds lint::object-to-string
  ];
}

export function added(bytes: Bytes): string {
  let text = "";
  text += bytes; // finds lint::object-to-string
  return text;
}

export function named(maybe: Maybe<Point>, found: Found<Bytes>): string {
  return `${maybe} ${found}`; // finds lint::object-to-string // finds lint::object-to-string
}

export function general<T extends Point>(value: T, map: Map<string, number>, late: Promise<string>): string[] {
  return [
    String(value), // finds lint::object-to-string
    String(map), // finds lint::object-to-string
    `${late}`, // finds lint::object-to-string
  ];
}

class Data {
  constructor(readonly length: number) {}
  toText(fatal: boolean = false): string {
    return fatal ? "" : `${this.length}`;
  }
}
class Coded {
  constructor(readonly length: number) {}
  toText(code: string): string {
    return code;
  }
}
class Hidden {
  constructor(readonly length: number) {}
  shown(): string {
    return this.toText();
  }
  private toText(): string {
    return `${this.length}`;
  }
}

export function rewritten(data: Data, some: { value: Data } | undefined): (string | undefined)[] {
  return [
    data.toString(), // finds lint::object-to-string
    some?.value.toString(), // finds lint::object-to-string
  ];
}

export function left(coded: Coded, hidden: Hidden, either: Data | string, data: Data): string[] {
  return [
    coded.toString(), // finds lint::object-to-string
    hidden.toString(), // finds lint::object-to-string
    either.toString(), // finds lint::object-to-string
    data["toString"](), // finds lint::object-to-string
  ];
}
