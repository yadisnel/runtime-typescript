// Functions called through a type whose rest parameter is at another place, or that only one of the two has.
type Reads = (first: string, ...rest: number[]) => string;

function call(read: Reads): string {
  return read("x", 1, 2);
}

function named(): string {
  return call((a, b, c) => a + `${b * c}`);
}

function later(): string {
  return call((a, b, ...all) => a + `${b}${all.length}`);
}

function earlier(): string {
  return call((...all: (string | number)[]) => `${all.length}`);
}

function gathered(): string {
  const read: (a: string, b?: string) => number = (...all: (string | undefined)[]) => all.length;
  return `${read("a")}${read("a", "b")}`;
}

function either(all: boolean): number {
  const one = (a: number, b: number): number => a - b;
  const many = (...values: number[]): number => values.length;
  const read: ((a: number, b: number) => number) | ((...values: number[]) => number) = all ? many : one;
  return read(5, 3);
}

class Shown {
  show(...all: string[]): string {
    return all.join("-");
  }
}

class Pair extends Shown {
  override show(a?: string, b?: string): string {
    return `${a}&${b}`;
  }
}

interface Named {
  show(a: string, b: string): string;
}

function methods(one: Shown, other: Named): string {
  return `${one.show("a", "b", "c")} ${other.show("d", "e")}`;
}

export function run(): string {
  const calls = [named(), later(), earlier(), gathered(), `${either(true)}${either(false)}`];
  return [...calls, methods(new Shown(), new Pair()), methods(new Pair(), new Shown())].join(" ");
}
