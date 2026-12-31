// @environment
// Literals of the interfaces whose class in the library has generic methods that the interface does not, and objects of
// a class where the interface has one.
function counted(words: Map<string, number>): string {
  words.set("one", 1);
  const had = words.has("one");
  const removed = words.delete("two");
  return `${words.get("one") ?? "none"}${had}${removed}${words.size}`;
}

function literalMap(said: string[]): Map<string, number> {
  const inner = new Map<string, number>([["two", 2]]);
  const map: Map<string, number> = {
    [Symbol.toStringTag]: "Map",
    get size() {
      return inner.size;
    },
    clear: () => {
      inner.clear();
    },
    delete: (key) => {
      said.push(key);
      return inner.delete(key);
    },
    forEach: (each) => {
      inner.forEach(each);
    },
    get: (key) => inner.get(key),
    has(key) {
      return inner.has(key);
    },
    set(key, value) {
      inner.set(key, value);
      return map;
    },
    entries: () => inner.entries(),
    keys: () => inner.keys(),
    values: () => inner.values(),
    [Symbol.iterator]: () => inner[Symbol.iterator](),
  };
  return map;
}

function weak(): string {
  const key = { name: "key" };
  let kept: object | undefined = undefined;
  const map: WeakMap<object, string> = {
    [Symbol.toStringTag]: "WeakMap",
    delete: (own) => own === kept,
    get: (own) => (own === kept ? "value" : undefined),
    has: (own) => own === kept,
    set(own) {
      kept = own;
      return map;
    },
  };
  const set: WeakSet<object> = {
    [Symbol.toStringTag]: "WeakSet",
    add(own) {
      kept = own;
      return set;
    },
    delete: () => false,
    has: (own) => own === kept,
  };
  const before = set.has(key);
  map.set(key, "value");
  return `${before}${map.get(key) ?? "none"}${set.has(key)}${map.delete({})}`;
}

function registry(): string {
  const said: string[] = [];
  const made: FinalizationRegistry<string> = {
    [Symbol.toStringTag]: "FinalizationRegistry",
    register: (_target, held, token) => {
      said.push(held, String(token === undefined));
    },
    unregister: () => true,
  };
  made.register({}, "held");
  made.register({}, "token", {});
  return `${said.join("")}${made.unregister({})}`;
}

function exception(): string {
  const error: DOMException = { name: "AbortError", message: "stopped", code: "ERR_DOM_EXCEPTION" };
  return `${error.name}${error.message}${error.code}${error.stack ?? "none"}${error.cause === undefined}`;
}

/** A source of random bytes for the tests. */
class Fixed implements Crypto {
  readonly subtle = crypto.subtle;
  getRandomValues<T extends ArrayBufferView | null>(array: T): T {
    return array;
  }
  randomUUID(): `${string}-${string}-${string}-${string}-${string}` {
    return "0-1-2-3-4";
  }
}

function random(source: Crypto): string {
  return `${source.getRandomValues(new Uint8Array(3)).join("")}${source.randomUUID()}`;
}

export function run(): string {
  const said: string[] = [];
  const parts = [counted(literalMap(said)), said.join(""), counted(new Map()), weak(), registry(), exception()];
  return [...parts, random(new Fixed())].join(" ");
}
