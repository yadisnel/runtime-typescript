class Letters implements Iterable<string> {
  private at = 0;

  [Symbol.iterator](): Letters {
    return this;
  }

  next(): IteratorResult<string> {
    return this.at < 2 ? { done: false, value: "pq"[this.at++]! } : { done: true, value: undefined };
  }
}

function joined(values: number[] | string[]): string {
  let out = "";
  for (const value of values) out += `${value};`;
  return out;
}

function mixed(values: number[] | Iterable<string> | [boolean, number]): string {
  let out = "";
  for (const value of values) out += `${typeof value}:${value} `;
  return out;
}

function start(values: string | string[]): string {
  const [a, ...rest] = values;
  return `${a}${rest.length}`;
}

function all(values?: readonly number[] | null): number {
  return [...(values ?? [])].length;
}

export function run(): string {
  let out = `${joined([1, 2])} ${joined(["a"])} ${joined([])}|`;
  out += `${mixed([1])}${mixed(["b"])}${mixed(new Letters())}${mixed([true, 5])}${mixed("hi")}|`;
  out += `${start("xyz")} ${start(["ab", "c"])} ${all()} ${all([1, 2])} ${all(null)}`;
  return out;
}
