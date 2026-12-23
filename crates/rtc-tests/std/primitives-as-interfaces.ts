interface Sized {
  readonly length: number;
}

interface Finder {
  includes(value: string): boolean;
  indexOf(value: string): number;
}

interface Shown {
  toString(): string;
}

interface Cut {
  slice(from: number, to?: number): Cut;
  readonly length: number;
}

class Id {
  readonly #value: number;

  constructor(value: number) {
    this.#value = value;
  }

  toString(): string {
    return `id ${this.#value}`;
  }
}

class Range {
  readonly length: number;

  constructor(length: number) {
    this.length = length;
  }

  slice(from: number, to = this.length): Range {
    return new Range(to - from);
  }
}

function longest(first: Sized, second: Sized): number {
  return first.length > second.length ? first.length : second.length;
}

function found(finder: Finder): string {
  return `${finder.includes("b")} ${finder.indexOf("b")}`;
}

function shown(value: Shown): string {
  return value.toString();
}

function cut(value: Cut): string {
  const rest = value.slice(1);
  return `${rest.length} ${rest.slice(1, 2).length}`;
}

function kind(value: Sized): string {
  return typeof value === "string" ? `text ${value}` : `object ${value.length}`;
}

export function run(): string {
  const sizes: Sized[] = ["abc", [1, 2], { length: 9 }];
  const text: Sized = "same";
  const again: Sized = ["sa", "me"].join("");
  return [
    longest("abcd", [1, 2]),
    longest({ length: 7 }, "abcd"),
    found("abc"),
    found(["a", "b"]),
    shown("text"),
    shown(12.5),
    shown(true),
    shown(10n),
    shown(new Id(4)),
    shown([1, 2]),
    cut("abcd"),
    cut([1, 2, 3]),
    cut(new Range(6)),
    kind("abc"),
    kind(new Range(3)),
    sizes.map((size) => size.length).join(),
    `${text === again} ${text === sizes[0]}`,
  ].join("|");
}
