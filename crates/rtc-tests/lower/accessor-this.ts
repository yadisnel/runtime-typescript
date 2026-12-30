// The accessors of an object literal use the object as `this` (003 contracts/strict-rules.md): in an arrow of theirs, in a
// literal of a method of a class, and when the object is seen with another type.
interface Counter {
  count: number;
  readonly doubled: number;
  label: string;
}

interface Doubled {
  readonly doubled: number;
}

function makeCounter(start: number): Counter {
  let label = "counter";
  return {
    count: start,
    get doubled(): number {
      return this.count * 2;
    },
    get label(): string {
      return `${label}${this.count}`;
    },
    set label(value: string) {
      label = `<${value}>`;
      this.count += 1;
    },
  };
}

class Box {
  size = 100;
  make(): { size: number; readonly all: number[]; readonly own: number } {
    const outer = this.size;
    return {
      size: 3,
      get all() {
        return [1, 2].map((n) => n * this.size);
      },
      get own() {
        return this.size + outer;
      },
    };
  }
}

function doubled(value: Doubled): number {
  return value.doubled;
}

export function run(): string {
  const c = makeCounter(5);
  c.count += 1;
  let out = `${c.doubled} ${c.label}`;
  c.label = "renamed";
  out += `;${c.count} ${c.doubled} ${c.label} ${doubled(c)}`;
  const made = new Box().make();
  made.size = 4;
  out += `;${made.all.join()} ${made.own}`;
  const other = makeCounter(1);
  other.count = 10;
  out += `;${other.doubled} ${c.doubled}`;
  const copy = { ...other };
  other.count = 20;
  out += `;${copy.doubled} ${other.doubled}`;
  return out;
}
