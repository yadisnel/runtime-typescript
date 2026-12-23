// Constructors with overloads: with other counts of parameters, with fields, inherited and passed to the superclass.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

class Span {
  readonly from: number;
  readonly to: number;

  constructor(to: number);
  constructor(from: number, to: number);
  constructor(text: string);
  constructor(first: number | string, second?: number) {
    if (typeof first === "string") {
      this.from = 0;
      this.to = first.length;
    } else {
      this.from = second === undefined ? 0 : first;
      this.to = second ?? first;
    }
  }

  get length(): number {
    return this.to - this.from;
  }
}

class Named extends Span {
  name = "named";
}

class Fixed extends Span {
  constructor(readonly label: string) {
    super(1, 5);
  }
}

class Box<T> {
  readonly items: T[];
  constructor(item: T);
  constructor(items: T[], copies: number);
  constructor(value: T | T[], copies?: number) {
    this.items = copies === undefined ? [value as T] : [];
    for (let i = 0; i < (copies ?? 0); i++) this.items.push(...(value as T[]));
  }
}

class Tag {
  constructor(text: string);
  constructor(readonly value: unknown) {}
}

export function run(): string {
  show(new Span(4).length, new Span(1, 3).length, new Span("hello").length);
  show(new Named(2, 9).length, new Named("ab").name, new Fixed("f").length);
  show(new Box(7).items.join(), new Box(["a", "b"], 2).items.join());
  show(new Tag("t").value === "t");
  const make = Span;
  show(new make(6).length, new make(6, 8).length);
  return lines.join(" | ");
}
