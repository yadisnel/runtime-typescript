class Even {
  static [Symbol.hasInstance](value: unknown): boolean {
    return typeof value === "number" && value % 2 === 0;
  }
}

class Named {
  readonly [Symbol.toStringTag] = "Named";
}

class Got {
  get [Symbol.toStringTag](): string {
    return "Got";
  }

  described(hint: string): string {
    return `(${hint})`;
  }
}

class Late extends Got {
  override get [Symbol.toStringTag](): string {
    return `Late ${super[Symbol.toStringTag]}`;
  }

  override described(hint: string): string {
    return `${hint} ${super["described"](hint)}`;
  }
}

class Odd extends Even {}

function sorted(value: unknown): string {
  return value instanceof Whole ? value.toFixed(1) : `${typeof value}`;
}

const Whole = {
  [Symbol.hasInstance](value: unknown): value is number {
    return typeof value === "number";
  },
};

export function run(): string {
  const two: unknown = 2;
  const three: unknown = 3;
  return [
    two instanceof Even, three instanceof Even, two instanceof Odd, sorted(2), sorted("a"),
    `${new Named()}`, `${new Got()}`, String(new Late()), new Late().described("late"), "" + { [Symbol.toStringTag]: "Literal" },
    new Map<string, number>()[Symbol.toStringTag], `${new Map<string, number>()}`,
  ].join("|");
}
