class Letters implements Iterable<string> {
  private at = 0;

  [Symbol.iterator](): Letters {
    return this;
  }

  next(): IteratorResult<string> {
    return this.at < 1 ? { done: false, value: `l${this.at++}` } : { done: true, value: undefined };
  }
}

function kind(value: unknown): string {
  return typeof value === "string" ? `text ${value}` : typeof value;
}

function same(a: Iterable<string>, b: Iterable<string>): boolean {
  return a === b;
}

function facts(value: Iterable<string>): string {
  const isText = typeof value === "string";
  return `${typeof value} ${isText} ${value ? "some" : "none"} ${value instanceof Letters} ${kind(value)}`;
}

function widened(value: Iterable<string>): string {
  const wide: Iterable<string | number> = value;
  let out = kind(wide);
  for (const part of wide) out += `,${part}`;
  return out;
}

function optional(value?: Iterable<string>): string {
  return `${typeof value} ${value ? "some" : "none"} ${value === undefined}`;
}

export function run(): string {
  const list = ["a"];
  const letters = new Letters();
  let out = `${facts("añ")}; ${facts("")}; ${facts(list)}; ${facts(letters)}`;
  out += `; ${same("ab", `${list[0]!}b`)} ${same("a", list)} ${same(list, list)} ${same(letters, letters)}`;
  out += ` ${same(list, ["a"])} ${same("a", "b")}`;
  out += `; ${widened("xy")} ${widened(list)} ${widened(letters)}`;
  out += `; ${optional("")} ${optional("z")} ${optional()} ${optional(list)}`;
  return out;
}
