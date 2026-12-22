// Classes declared in a function: each run of the declaration makes another class, with its own captures and statics.

interface Named {
  name(): string;
}

function maker(prefix: string): (n: number) => Named {
  let made = 0;
  class Item {
    readonly n: number;
    constructor(n: number) {
      this.n = n;
      made += 1;
    }
    name(): string {
      return `${prefix}${this.n}/${made}`;
    }
  }
  return (n) => new Item(n);
}

function counters(start: number): string {
  class Counter {
    static total = start;
    static bump(by: number): number {
      Counter.total += by;
      return this.total;
    }
    readonly id = Counter.bump(1);
    twin(): Counter {
      return new Counter();
    }
    isMine(other: Counter): boolean {
      return other instanceof Counter;
    }
  }
  const first = new Counter();
  const second = first.twin();
  return `${first.id} ${second.id} ${Counter.total} ${first.isMine(second)}`;
}

function inherited(step: number): string {
  class Base {
    static tag = "base";
    size = step;
    area(): number {
      return this.size * step;
    }
    static of(): string {
      return `of ${this.tag}`;
    }
  }
  const extra = step * 100;
  class Derived extends Base {
    override area(): number {
      return super.area() + extra;
    }
    static both(): string {
      return super.of() + Derived.tag;
    }
  }
  const shapes: Base[] = [new Base(), new Derived()];
  let text = "";
  for (const shape of shapes) {
    text += `${shape.area()},${shape instanceof Derived} `;
  }
  return text + Derived.both() + Derived.of();
}

function hoisted(): string {
  const early = () => new Late("x").text();
  class Late {
    constructor(readonly value: string) {}
    text(): string {
      return this.value + other();
    }
  }
  function other(): string {
    return new Late("!").value;
  }
  return early();
}

function eachStep(): string {
  const all: Named[] = [];
  for (let i = 0; i < 3; i++) {
    class Step {
      name(): string {
        return `s${i}`;
      }
    }
    all.push(new Step());
  }
  let text = "";
  for (const step of all) {
    text += step.name();
  }
  return text;
}

function sameClass(): string {
  const tests: ((value: object) => boolean)[] = [];
  const objects: object[] = [];
  for (let i = 0; i < 2; i++) {
    class Own {
      x = i;
    }
    tests.push((value) => value instanceof Own);
    objects.push(new Own());
  }
  let text = "";
  for (const test of tests) {
    for (const object of objects) {
      text += test(object) ? "y" : "n";
    }
  }
  return text;
}

function nested(): string {
  class Outer {
    constructor(readonly level: number) {}
    down(): string {
      const outer = this.level;
      class Inner {
        up(): Outer {
          return new Outer(outer + 1);
        }
      }
      return `${new Inner().up().level}`;
    }
  }
  return new Outer(1).down();
}

let blocks = "";
{
  const hidden = "h";
  class InBlock {
    static made = 0;
    static {
      const add = () => {
        InBlock.made += 2;
      };
      add();
      this.made += 1;
    }
    show(): string {
      return hidden + InBlock.made;
    }
  }
  blocks = new InBlock().show();
}

export function run(): string {
  const a = maker("a");
  const b = maker("b");
  a(1);
  const first = a(2);
  const texts = [first.name(), b(3).name(), counters(10), counters(20), inherited(2), hoisted(), eachStep()];
  texts.push(sameClass(), nested(), blocks);
  let out = "";
  for (const text of texts) {
    out += `${text}\n`;
  }
  return out;
}
