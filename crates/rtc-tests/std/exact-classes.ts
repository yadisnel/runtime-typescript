// The class of `const x = new C()` is known where `x` is used, also when another class extends `C` or has its members.
class Base {
  size = 1;

  get double(): number {
    return this.size * 2;
  }

  name(): string {
    return "base";
  }

  shown(): string {
    return `${this.name()} ${this.size}`;
  }
}

class Derived extends Base {
  override size = 2;

  override get double(): number {
    return this.size * 20;
  }

  override name(): string {
    return "derived";
  }
}

class Alike {
  size = 3;
  double = 30;

  name(): string {
    return "alike";
  }

  shown(): string {
    return "alike too";
  }
}

interface Named {
  size: number;
  readonly double: number;
  name(): string;
  extra?(): string;
}

class WithField {
  size = 4;
  double = 40;
  name = (): string => `field ${this.size}`;
}

class Box<T> {
  readonly #held: T;

  constructor(held: T) {
    this.#held = held;
  }

  get(): T {
    return this.#held;
  }
}

function told(value: Named): string {
  return `${value.name()} ${value.size} ${value.double} ${value.extra?.() ?? "none"}`;
}

export function run(): string {
  const out: string[] = [];
  const base = new Base();
  const derived: Base = new Derived();
  const alike: Named = new Alike();
  const field: Named = new WithField();
  out.push(base.name(), base.shown(), `${base.double}`);
  out.push(derived.name(), derived.shown(), `${derived.double}`);
  out.push(alike.name(), `${alike.double}`, alike.extra?.() ?? "none");
  out.push(field.name(), `${field.size}`);
  base.size += 4;
  derived.size = 7;
  field.size = 8;
  out.push(base.shown(), derived.shown(), `${derived.double}`, field.name());

  // A variable that changes may hold an object of another class.
  let either: Base = new Base();
  out.push(either.name());
  for (let i = 0; i < 2; i += 1) {
    const inside: Base = i === 0 ? new Base() : new Derived();
    either = new Derived();
    const own = new Base();
    own.size = i;
    const read = (): string => `${own.shown()} ${inside.name()}`;
    out.push(either.name(), own.shown(), read());
  }

  const copy = derived;
  const { size } = derived;
  out.push(copy.name(), `${size}`, new Derived().name(), new Base().shown());
  const text = new Box("t");
  const number = new Box(5);
  out.push(text.get().toUpperCase(), number.get().toFixed(1));
  const map = new Map([["a", 1]]);
  const set = new Set([1, 2, 2]);
  map.set("b", 2);
  out.push(`${map.size} ${map.get("b")} ${set.size} ${set.has(2)}`);
  out.push(told(base), told(derived), told(alike), told(field));
  return out.join("\n");
}
