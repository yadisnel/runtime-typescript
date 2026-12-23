// A function called through a type whose rest parameter is at another place, or that only one of the two has.
type Reads = (first: string, ...rest: number[]) => string;

function three(read: Reads): string {
  return read("x", 1, 2, 3);
}

function none(read: Reads): string {
  return read("x");
}

function spread(read: Reads, all: number[]): string {
  return read("y", ...all, 9);
}

function named(read: (a: string, b: string, c?: string) => string): string {
  return `${read("a", "b")} ${read("a", "b", "c")}`;
}

function sum(...all: number[]): number {
  return all.reduce((total, one) => total + one, 0);
}

function shown(...all: unknown[]): string {
  return all.map(String).join("+");
}

class Counter {
  count = 0;
  add(...by: number[]): number {
    this.count += sum(...by);
    return this.count;
  }
}

export function run(): string {
  const out: string[] = [];
  out.push([three, none].map((call) => call((a) => a)).join());
  out.push(three((a, b) => `${a}${b}`), none((a, b?: number) => `${a}${b}`));
  out.push(three((a, b, c, d, e?: number) => `${a}${b}${c}${d}${e}`));
  out.push([three, none].map((call) => call((a, b?: number, ...c: number[]) => `${a}${b}:${c.length}`)).join());
  out.push([three, none].map((call) => call((...all: (string | number)[]) => all.join("/"))).join());
  out.push([three, none].map((call) => call((a, ...all) => a + sum(...all))).join());
  out.push(spread((a, b, c) => `${a}${b}${c}`, [4, 5]), spread(shown, []));
  out.push(named((...all: (string | undefined)[]) => all.join("-")), named((a, ...all: (string | undefined)[]) => `${a}:${all.length}`), named(shown));

  const two: Reads = (a: string, b: number, c: number) => `${a}${b * c}`;
  const list: Reads[] = [two, (...all: (string | number)[]) => `${all.length}`, shown];
  out.push(list.map((read) => read("z", 7, 8)).join());

  const joined: (...all: string[]) => string = (...all) => all.join("");
  const either: ((...all: string[]) => string) | ((a: string, b: string) => string) =
    out.length > 0 ? (a: string, b: string) => `${b}${a}` : joined;
  const other: typeof either = out.length > 0 ? joined : either;
  out.push(either("p", "q"), other("p", "q"));

  const counter = new Counter();
  const add: (a: number, b: number) => number = (a, b) => counter.add(a, b);
  const all: (...by: number[]) => number = add;
  out.push(`${all(1, 2)} ${all(3, 4, 5)}`);

  const bound = shown.bind(null, "first");
  const pair: (a: number, b: string) => string = bound;
  out.push(bound(), pair(1, "b"));

  out.push("a1b22".replace(/\d+/g, (m) => `<${m}>`));
  out.push("a1b22".replace(/([a-z])(\d+)/g, (_, letter: string, digits: string) => digits + letter));
  out.push("a1b22".replace(/\d/, (m: string, at: number, whole: string) => `${m}${at}${whole}`));
  out.push("ab".replace(/(x)?b/, (m: string, x: string | undefined) => `${x === undefined}`));
  out.push("a.b".replaceAll(".", (m: string, at: number) => `${m}${at}`));
  return out.join("\n");
}
