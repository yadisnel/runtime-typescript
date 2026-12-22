// What a call finds: overrides with another signature, accessors, statics of a superclass, and receivers of several classes.
class Base {
  static made = 0;
  static log: string | undefined;
  static {
    Base.log = "start";
    this.made += 1;
  }
  static get total(): number {
    return Base.made * 10;
  }
  static set total(value: number) {
    this.made = value;
  }
  static create(name: string): Base {
    return new Base(name);
  }
  note: string | undefined;
  constructor(protected name: string = "none") {}
  get label(): string {
    return `base ${this.name}`;
  }
  set label(value: string) {
    this.name = value;
  }
  join(...parts: string[]): string {
    let out = this.name;
    for (const part of parts) {
      out += `-${part}`;
    }
    return out;
  }
  find(key: string): number | string {
    return `${key}?`;
  }
  run(): void {
    this.name += "!";
  }
}

class Derived extends Base {
  static override create(name: string): Derived {
    const made = super.create(name);
    return new Derived(made.label);
  }
  static double(): number {
    return super.total * 2;
  }
  readonly shout = (): string => `${super.label}/${this.#hidden()}`;
  constructor(name: string) {
    const upper = `<${name}>`;
    super(upper);
    this.note = "noted";
  }
  #hidden(): string {
    return `hidden ${this.name}`;
  }
  override get label(): string {
    return `derived ${super.label}`;
  }
  override set label(value: string) {
    super.run();
    this.name = `${this.name}${value}`;
  }
  override find(key: string | number, times: number = 2): number {
    return typeof key === "number" ? key : times;
  }
  override run(): number {
    super.run();
    return 1;
  }
}

class Other {
  label = "other";
  find(): string {
    return "found";
  }
}

interface Labelled {
  label: string;
  find(key: string): number | string;
}

function describe(item: Labelled): string {
  const { label } = item;
  item.label = "new";
  return `${label}>${item.label}:${item.find("k")}`;
}

function maybe(item: Base | undefined): string {
  return `${item?.label} ${item?.join("x", "y")}`;
}

function base(item: Base): string {
  item.run();
  return `${item.find("q")} ${item.join(...["a", "b"])}`;
}

export function run(): string {
  const derived = Derived.create("n");
  let out = `${derived.label};${derived.shout()};${derived.note} ${new Base().note}`;
  out += `;${describe(new Base("b"))};${describe(derived)};${describe(new Other())}`;
  out += `;${describe({ label: "own", find: (key) => key === "k" ? 7 : 8 })}`;
  out += `;${maybe(undefined)};${maybe(derived)};${base(derived)};${base(new Base())}`;
  Base.total = 4;
  out += `;${Derived.made} ${Derived.total} ${Derived.double()} ${Base.log}`;
  return out;
}
