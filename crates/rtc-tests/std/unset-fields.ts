// A field read before it has a value throws `ERR_TDZ`, and gives `undefined` when its type has it (JD-067).
function told(read: () => unknown): string {
  try {
    return String(read());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "other";
  }
}

class Given {
  text!: string;
  count!: number;
  flag!: boolean;
  list!: number[];
  maybe: string | undefined;
  #hidden!: string;
  hidden(): string {
    return this.#hidden;
  }
  hide(): void {
    this.#hidden = "h";
  }
}

class Early {
  readonly seen: string;
  readonly name: string;
  constructor() {
    this.seen = told(() => this.label());
    this.name = "n";
  }
  label(): string {
    return `<${this.name}>`;
  }
}

class Base {
  readonly first: string;
  constructor() {
    this.first = told(() => this.describe());
  }
  describe(): string {
    return "base";
  }
}
class Derived extends Base {
  readonly size = 3;
  readonly extra: string | undefined = "e";
  override describe(): string {
    return `derived ${this.size}`;
  }
}
class Quiet extends Base {
  readonly extra: string | undefined = "e";
  override describe(): string {
    return `quiet ${this.extra}`;
  }
}

function look(value: Leaky): string {
  return told(() => value.after.length);
}
class Leaky {
  readonly before = "b";
  readonly look: string;
  readonly after: string;
  constructor() {
    this.look = look(this);
    this.after = "after";
  }
}

class Area {
  readonly start: string;
  readonly #side: number;
  constructor(side: number) {
    this.start = told(() => this.area);
    this.#side = side;
  }
  get area(): number {
    return this.#side * this.#side;
  }
}

class Reset {
  total!: number;
  constructor() {
    this.reset();
  }
  reset(): void {
    this.total = 0;
  }
}

class Box<T> {
  held!: T;
}

interface Texted {
  text: string;
}
function through(value: Texted): string {
  return told(() => value.text);
}

export function run(): string {
  const given = new Given();
  const before = [
    told(() => given.text),
    told(() => given.count),
    told(() => given.flag),
    told(() => given.list.length),
    told(() => given.maybe),
    told(() => given.hidden()),
    told(() => given.count++),
    through(given),
    through({ text: "plain" }),
    told(() => {
      const { text } = given;
      return text;
    }),
  ];
  given.text = "";
  given.count = 0;
  given.flag = false;
  given.list = [];
  given.hide();
  const after = [given.text, given.count, given.flag, given.list.length, given.hidden(), through(given)];
  const early = new Early();
  const derived = new Derived();
  const leaky = new Leaky();
  const area = new Area(3);
  const reset = new Reset();
  reset.total++;
  const box = new Box<number>();
  const loose = new Box<number | undefined>();
  const held = told(() => box.held);
  box.held = 1;
  return [
    ...before,
    after.join(),
    `${early.seen} ${early.label()}`,
    `${derived.first} ${derived.describe()}`,
    new Quiet().first,
    `${leaky.look} ${look(leaky)}`,
    `${area.start} ${area.area}`,
    reset.total,
    `${held} ${box.held} ${told(() => loose.held)}`,
  ].join("\n");
}
