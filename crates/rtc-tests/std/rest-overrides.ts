// A method that a subclass writes with its rest parameter at another place, or that only one of the two has, called through
// each class and through an interface that several classes answer for.
class Base {
  show(a: string, b?: number): string {
    return `base ${a} ${b}`;
  }

  list(...all: number[]): string {
    return `base ${all.join("+")}`;
  }

  tell(a: string): string {
    return `base ${a}`;
  }
}

class Gathers extends Base {
  override show(...all: (string | number | undefined)[]): string {
    return `gathers ${all.length} ${all.join("+")}`;
  }

  override list(first?: number, ...others: number[]): string {
    return `gathers ${first} ${others.length}`;
  }

  override tell(a: string, ...more: string[]): string {
    return `gathers ${a} ${more.join("+")}`;
  }
}

class Names extends Gathers {
  override list(a?: number, b?: number, c?: number): string {
    return `names ${a} ${b} ${c}`;
  }

  override tell(a: string): string {
    return `names ${a}`;
  }
}

interface Lists {
  list(first: number, second: number): string;
}

interface ListsAll {
  list(first: number, ...others: number[]): string;
}

function shown(one: Base): string {
  return [one.show("a", 1), one.list(1, 2, 3), one.list(), one.tell("t")].join(" | ");
}

function told(one: Gathers): string {
  return [one.tell("t", "u", "v"), one.show("a", 1), one.list(4, 5, 6)].join(" | ");
}

function listed(one: Lists, other: ListsAll): string {
  return [one.list(7, 8), other.list(9), other.list(9, 10, 11)].join(" | ");
}

export function run(): string {
  const all = [new Base(), new Gathers(), new Names()];
  const out = all.map(shown);
  out.push(told(new Gathers()), told(new Names()));
  for (const one of all) {
    out.push(listed(one, one));
  }
  return out.join("\n");
}
