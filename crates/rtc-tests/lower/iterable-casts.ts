class Pair implements Iterable<number> {
  private at = 0;

  constructor(readonly name: string) {}

  [Symbol.iterator](): Pair {
    return this;
  }

  next(): IteratorResult<number> {
    return this.at < 2 ? { done: false, value: this.at++ } : { done: true, value: undefined };
  }
}

function count(values: Iterable<unknown>): number {
  let total = 0;
  for (const _ of values) total++;
  return total;
}

function named(values: Iterable<number> | Pair | string): string {
  if (typeof values === "string") return values;
  return values instanceof Pair ? values.name : `${count(values)}`;
}

function cast(value: Iterable<number> | string): number {
  return count(value as Iterable<number>);
}

function kind(value: unknown): string {
  return `${typeof value}`;
}

function strings(value: Iterable<string> | Iterable<number>): string {
  let out = "";
  for (const part of value) out += `${typeof part}${part}`;
  return out;
}

export function run(): string {
  const list: Iterable<number> = [1, 2, 3];
  const pair: Iterable<number> = new Pair("p");
  let out = `${named(list)} ${named(pair)} ${named("s")} ${named(new Pair("q"))}`;
  out += ` ${cast(list)} ${cast(new Pair("r"))} ${count("añ")} ${count([null, "x"])}`;
  out += ` ${kind(list)} ${kind(pair)}`;
  out += ` ${(list as unknown) === list}`;
  out += ` ${strings(["a"])} ${strings([1])} ${strings(new Pair("t"))} ${strings("z")}`;
  return out;
}
