// The primitive of an object: which of its members a template, a sum, an order and a number ask for it.

const log: string[] = [];

class Money {
  constructor(readonly cents: number) {}

  valueOf(): number {
    log.push(`v${this.cents}`);
    return this.cents;
  }

  toString(): string {
    log.push(`s${this.cents}`);
    return `$${this.cents / 100}`;
  }
}

class Euro extends Money {
  override valueOf(): number {
    return super.valueOf() * 2;
  }
}

class Temperature {
  constructor(private readonly degrees: number) {}

  [Symbol.toPrimitive](hint: string): string | number {
    return hint === "number" ? this.degrees : `${hint}:${this.degrees}`;
  }
}

class Tag {
  constructor(private readonly name: string) {}

  toString(): string {
    return this.name;
  }
}

class Itself {
  valueOf(): Itself {
    return this;
  }

  toString(): string {
    return "7";
  }
}

class Big {
  valueOf(): bigint {
    return 2n ** 70n;
  }

  toString(): string {
    return "big";
  }
}

class Day extends Date {
  override toString(): string {
    return `day ${this.getTime()}`;
  }
}

function texts(): string {
  const money = new Money(150);
  const date = new Date(0);
  const converted = [
    `${money}`, String(money), money + "", "=" + money, `${new Temperature(3)}`, new Temperature(3) + "!",
    `${new Tag("a")}` + new Tag("b"), `${new Day(5)}`, new Day(5) + "?", new Itself() + "", new Big() + "",
    `${new Big()}`,
  ];
  return `${converted.join("|")} ${`${date}` === date.toString()} ${date + "" === date.toString()}`;
}

function orders(): string {
  const [small, large] = [new Money(1), new Euro(1)];
  return [
    small < large, small > large, small <= small, large >= small, new Date(1) < new Date(2), new Date(1) >= new Day(1),
    new Date(NaN) < new Date(2), new Tag("a") < new Tag("b"), new Tag("10") > new Tag("9"),
    new Temperature(-1) < new Temperature(1), new Itself() <= new Itself(), new Big() > new Big(),
  ].join("|");
}

function numbers(): string {
  const date = new Date(86400000);
  return [
    +date, -date, ~new Money(5), Number(date), Number(new Euro(4)), +new Tag("0x10"), +new Tag("a"),
    -new Temperature(9), +new Itself(), Number([5]), Number([]), Number({}),
  ].join("|");
}

function literals(): string {
  const plain = { valueOf: () => 4, toString: () => "four" };
  const none = { a: 1 };
  return [`${plain}`, plain + "", `${+plain}`, `${plain < { valueOf: () => 5 }}`, none + "", `${+none}`].join("|");
}

export function run(): string {
  const parts = [texts(), orders(), numbers(), literals()];
  return `${parts.join("\n")}\n${log.join("")}`;
}
