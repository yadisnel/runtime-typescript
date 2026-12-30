// `super.name = value` (007 FR-001): the setter of the superclass runs on the object, and a static member is written.

const lines: string[] = [];

class Account {
  static opened = 0;
  protected cents = 0;
  get balance(): number {
    return this.cents / 100;
  }
  set balance(value: number) {
    lines.push(`set ${value}`);
    this.cents = value * 100;
  }
}

class Checked extends Account {
  static override opened = 5;
  override get balance(): number {
    return super.balance;
  }
  override set balance(value: number) {
    super.balance = value < 0 ? 0 : value;
  }
  add(value: number): number {
    super.balance += value;
    const given = (super.balance = super.balance + 1);
    const before = super.balance++;
    return given + before;
  }
  later(value: number): () => void {
    return () => {
      super.balance = value;
    };
  }
}

class Named<T> {
  #name: T | undefined = undefined;
  get name(): T | undefined {
    return this.#name;
  }
  set name(value: T | undefined) {
    this.#name = value;
  }
}

class Tagged extends Named<string> {
  override get name(): string | undefined {
    return super.name;
  }
  override set name(value: string | undefined) {
    super.name = value === undefined ? undefined : `<${value}>`;
  }
}

export function run(): string {
  const account = new Checked();
  account.balance = -4;
  account.balance = 3;
  lines.push(`${account.add(2)} ${account.balance}`);
  account.later(8)();
  lines.push(`${account.balance}`);
  const tagged = new Tagged();
  tagged.name = "a";
  lines.push(`${tagged.name} ${Account.opened} ${Checked.opened}`);
  return lines.join("\n");
}
