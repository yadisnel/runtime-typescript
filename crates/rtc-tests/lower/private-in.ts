// `#name in value` (007 FR-001): whether the value is an object of the class that declares the name.

class Account {
  #balance: number;
  constructor(balance: number) {
    this.#balance = balance;
  }
  static read(value: unknown): number {
    return typeof value === "object" && value !== null && #balance in value ? value.#balance : -1;
  }
  static either(value: Account | { other: number }): number {
    if (#balance in value) {
      return value.#balance;
    }
    return value.other;
  }
  isLike(value: object): boolean {
    return [value].some((one) => #balance in one);
  }
}

class Savings extends Account {
  #balance = 9;
  static own(value: object): number {
    return #balance in value ? value.#balance : 0;
  }
}

class Box<T extends object> {
  #held: T;
  constructor(held: T) {
    this.#held = held;
  }
  static holds(value: object): boolean {
    return #held in value;
  }
  held(): T {
    return this.#held;
  }
}

class Outer {
  #mark = 1;
  static inner(value: object): boolean {
    class Inner {
      sees(one: object): boolean {
        return #mark in one;
      }
    }
    return new Inner().sees(value);
  }
  mark(): number {
    return this.#mark;
  }
}

function made(start: number) {
  class Counter {
    #count = start;
    same(value: object): boolean {
      return #count in value;
    }
    count(): number {
      return this.#count;
    }
  }
  return new Counter();
}

export function run(): string {
  const [account, savings] = [new Account(5), new Savings(7)];
  const [first, second] = [made(1), made(2)];
  return [
    [Account.read(account), Account.read(savings), Account.read({ balance: 1 }), Account.read(3), Account.read(null)],
    [Account.either(account), Account.either({ other: 2 })],
    [account.isLike(savings), account.isLike({}), account.isLike([])],
    [Savings.own(savings), Savings.own(account)],
    [Box.holds(new Box({ a: 1 })), Box.holds(new Box([1])), Box.holds(account), new Box([1]).held().length],
    [Outer.inner(new Outer()), Outer.inner({}), new Outer().mark()],
    [first.same(first), first.same(second), first.count() + second.count()],
  ]
    .map((line) => line.join(" "))
    .join("\n");
}
