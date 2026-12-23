// @environment
const KEY: unique symbol = Symbol("key");
const OTHER: unique symbol = Symbol("key");
const BARE: unique symbol = Symbol();
const COUNTED: unique symbol = Symbol(`n${7}`);

class Tagged {
  readonly mark: symbol = KEY;
  readonly maybe?: symbol;
}

const kind = (value: unknown): string => {
  if (typeof value === "symbol") {
    return `symbol of ${value.description ?? "nothing"}`;
  }
  return typeof value;
};

const reason = (run: () => unknown): string => {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error.message}` : "?";
  }
};

function either(value: string | symbol): string {
  return typeof value === "string" ? value.toUpperCase() : value.toString();
}

function described(value: { description?: string | undefined }): string {
  return value.description ?? "none";
}

function chosen(value: symbol | undefined): string {
  return value ? "there" : "missing";
}

interface Marked {
  a: number;
  [KEY]: number;
  [OTHER]?: string;
}

class Counter {
  [KEY] = 1;
  [OTHER](): number {
    return this[KEY] + 1;
  }
}

class Doubled extends Counter {
  override [OTHER](): number {
    return super[OTHER]() * 2;
  }
}

function properties(): string {
  const one: Marked = { a: 1, [KEY]: 2, [OTHER]: "x" };
  const copy: Marked = { ...one, a: 3 };
  copy[KEY] += 10;
  const { [KEY]: taken, ...rest } = copy;
  const counter = new Doubled();
  const names: string[] = [];
  counter[KEY]++;
  return [
    JSON.stringify(copy), Object.values(copy).join("+"), Object.entries(copy).join("+"), taken, rest[OTHER],
    one[KEY], counter[OTHER](), Object.keys(counter).length, KEY in copy, OTHER in counter, Symbol.iterator in counter,
    Symbol.iterator in names, "[KEY]" in copy,
  ].join();
}

export function run(): string {
  const all: symbol[] = [KEY, OTHER, BARE, COUNTED, Symbol.iterator, Symbol.asyncIterator];
  const counts = new Map<symbol, number>([[KEY, 1], [OTHER, 2]]);
  counts.set(KEY, 3).set(Symbol.iterator, 4);
  const mixed: unknown[] = [KEY, "key", 1, null, Symbol.dispose];
  const keyed = { [KEY]: 5, a: 1 };
  const held = { mark: KEY, a: 1, list: [KEY, 2] };
  const tagged = new Tagged();
  const same: symbol = KEY;
  const other: symbol = OTHER;
  return [
    all.map((one) => one.toString()).join(),
    all.map((one) => one.description === undefined ? "-" : one.description.length).join(),
    [same === KEY, same === other, same !== other, Symbol.iterator === Symbol.iterator, Object.is(same, KEY)].join(),
    [counts.get(KEY), counts.get(OTHER), counts.get(Symbol.iterator), counts.has(BARE), counts.size].join(),
    mixed.map(kind).join(),
    [either("text"), either(KEY), described(KEY), described({}), chosen(KEY), chosen(tagged.maybe)].join(),
    [keyed[KEY], Object.keys(keyed).join(), JSON.stringify(held), JSON.stringify(mixed)].join(),
    [all.indexOf(OTHER), all.includes(COUNTED), mixed.indexOf(KEY), new Set([...all, ...all]).size].join(),
    [typeof KEY, String(KEY), KEY.valueOf() === KEY, tagged.mark.description, !KEY].join(),
    [reason(() => all.join()), reason(() => Number(mixed[0])), reason(() => `${mixed[0]}`)].join(),
    [String(mixed[0]), String(BARE), BARE.description ?? "bare"].join(),
    properties(),
  ].join("\n");
}
