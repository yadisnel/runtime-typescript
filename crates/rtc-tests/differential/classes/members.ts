// The members of classes: accessors, private ones, static blocks, parameter properties, enums and decorators.

const steps: string[] = [];

function noted<This, Args extends unknown[], Result>(
  method: (this: This, ...args: Args) => Result,
  context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => Result>,
): (this: This, ...args: Args) => Result {
  const name = String(context.name);
  return function (this: This, ...args: Args): Result {
    steps.push(`${name}(${args.length})`);
    return method.apply(this, args);
  };
}

enum Level {
  Low = 1,
  Middle,
  High = Middle * 2 + 1,
}

enum Color {
  Red = "red",
  Blue = "blue",
}

class Account {
  static #count = 0;
  static readonly names: string[] = [];
  static {
    Account.names.push("first");
    steps.push(`block ${Account.names.length}`);
  }

  #balance = 0;

  constructor(readonly owner: string, protected level: Level = Level.Low) {
    Account.#count += 1;
    Account.names.push(owner);
  }

  static get count(): number {
    return Account.#count;
  }

  static isAccount(value: unknown): boolean {
    return typeof value === "object" && value !== null && #balance in value;
  }

  get balance(): number {
    return this.#balance;
  }

  set balance(value: number) {
    this.#checked(value);
    this.#balance = value;
  }

  #checked(value: number): void {
    if (value < 0) {
      throw new RangeError(`${this.owner} has no ${value}`);
    }
  }

  @noted
  add(...amounts: number[]): this {
    for (const amount of amounts) {
      this.balance += amount;
    }
    return this;
  }

  describe(): string {
    return `${this.owner} ${Level[this.level]} ${this.balance}`;
  }
}

class Saver extends Account {
  rate = 0.5;

  constructor(owner: string) {
    super(owner, Level.High);
  }

  override get balance(): number {
    return super.balance * (1 + this.rate);
  }

  override set balance(value: number) {
    super.balance = value;
  }

  override describe(): string {
    return `saver ${super.describe()}`;
  }
}

export function run(): string {
  const plain = new Account("Ana").add(1, 2, 3);
  const saver = new Saver("Luis");
  saver.add(10);
  saver.add(10, 20);
  steps.push(plain.describe(), saver.describe(), `${Account.count} ${Account.names.join()}`);
  steps.push(`${Account.isAccount(saver)} ${Account.isAccount({ balance: 1 })}`);
  try {
    plain.balance = -5;
  } catch (error) {
    steps.push(String(error));
  }
  steps.push(`${Level.High} ${Level[2] ?? "-"} ${Color.Blue} ${Object.values(Color).join()}`);
  steps.push(Object.keys(saver).join(), JSON.stringify(saver));
  return steps.join("\n");
}

console.log(run());
