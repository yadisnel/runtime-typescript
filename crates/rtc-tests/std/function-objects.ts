// The properties of a function that is a value, read and written by its type.

interface Counter {
  (by: number): number;
  total: number;
  readonly label: string;
  reset(): void;
}

interface Marked {
  (): string;
  mark?: string;
}

function counterFrom(start: number): Counter {
  const counter = (by: number): number => {
    counter.total += by;
    return counter.total;
  };
  counter.total = start;
  counter.label = `from ${start}`;
  counter.reset = (): void => {
    counter.total = start;
  };
  return counter;
}

export function shared(): string {
  shared.uses += 1;
  return `shared ${shared.uses}`;
}
shared.uses = 0;
shared.mark = "of the module";
shared.half = half;

function half(value: number): number {
  return value / 2;
}

// Its uses as a tag and with a type argument are calls, so its generic property never has to be a value.
function listed<Item = string>(strings: TemplateStringsArray, ...values: Item[]): string {
  return strings.join("?") + values.length;
}
listed.values = <T extends object>(rows: T[]): number => rows.length;

function markOf(marked: Marked): string {
  return `${marked()}: ${marked.mark ?? "no mark"}`;
}

interface Kept<A extends unknown[]> {
  (...args: A): void;
  last(): A | null;
}

function keeping<A extends unknown[]>(f: (...args: A) => void): Kept<A> {
  let given: A | null = null;
  const kept = (...args: A): void => {
    given = args;
    f(...args);
  };
  kept.last = (): A | null => given;
  return kept;
}

function memberOf(value: Counter | { total: number }): number {
  return value.total;
}

function twoOf(): { first: Counter; same: boolean } {
  const first = counterFrom(100);
  const again: Counter = first;
  return { first, same: again === first };
}

export function run(): string {
  const lines: string[] = [];
  const one = counterFrom(1);
  const other = counterFrom(10);
  one(2);
  one(3);
  other(5);
  lines.push(`${one.label} ${one.total}, ${other.label} ${other.total}`);
  one.total = 50;
  one.total += 1;
  lines.push(`${one(1)} ${one.total}`);
  one.reset();
  lines.push(`${one.total} ${other.total}`);

  const { label, total } = other;
  lines.push(`${label} ${total}`);
  const all: Counter[] = [one, other, counterFrom(7)];
  lines.push(all.map((counter) => counter.total).join());
  for (const counter of all) {
    counter.reset();
  }
  lines.push(all.map((counter) => counter(1)).join());
  lines.push(`${memberOf(one)} ${memberOf({ total: 9 })}`);

  const two = twoOf();
  lines.push(`${two.first.label} ${two.same} ${all.includes(one)} ${all.indexOf(other)}`);
  const kinds = new Map<Counter, string>([[one, "one"], [other, "other"]]);
  lines.push(`${kinds.get(all[1] ?? one)} ${typeof one}`);

  lines.push(markOf(shared), markOf(() => "plain"));
  const module = shared;
  module.uses = 40;
  lines.push(`${shared()} ${module.uses} ${module.half(9)}`);

  const seen: string[] = [];
  const kept = keeping((text: string, times: number) => {
    seen.push(text.repeat(times));
  });
  const before = kept.last();
  kept("ab", 2);
  kept("c", 3);
  const [text, times] = kept.last() ?? ["none", 0];
  lines.push(`${before === null} ${text} ${times} ${seen.join()}`);

  const maybe: Counter | undefined = all.at(-1);
  lines.push(`${maybe?.label} ${maybe?.total}`);
  maybe?.reset();
  lines.push(`${maybe?.(4)}`);
  const rows = new Map<string, number>([["a", 1]]);
  lines.push(`${listed`a ${1} b`} ${listed<number>`${2}`} ${listed.values([{ a: 1 }])} ${[...rows.values()].join()}`);
  return lines.join("\n");
}
