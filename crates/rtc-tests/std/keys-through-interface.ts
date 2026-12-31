// A class whose `get` takes the names of its own type is called through an interface whose `get` takes any text.
interface Jar {
  get(name: string): readonly { readonly name: string }[];
  set(name: string, value: string): void;
}

interface Read {
  get(name: string): string | number;
}

class Store<S extends object> {
  readonly #all: S;

  constructor(all: S) {
    this.#all = all;
  }

  get<K extends keyof S>(key: K): S[K] {
    return this.#all[key];
  }

  set<K extends keyof S & string>(key: K, value: S[K]): void {
    this.#all[key] = value;
  }
}

class Cookies implements Jar {
  readonly #names: string[] = [];

  get(name: string): readonly { readonly name: string }[] {
    return this.#names.filter((own) => own === name).map((own) => ({ name: own }));
  }

  set(name: string, value: string): void {
    this.#names.push(name, value);
  }
}

function sent(jar: Jar | undefined): number {
  jar?.set("a", "b");
  return jar === undefined ? 0 : jar.get("a").length;
}

function read(from: Read, names: readonly string[]): string {
  return names.map((name) => String(from.get(name))).join();
}

export function run(): string {
  const store = new Store({ a: 1, b: "x" });
  store.set("a", 2);
  const none = new Store<object>({});
  const numbers: Read = new Store({ c: 3 });
  const same = none === new Store<object>({});
  return `${store.get("a")} ${store.get("b")} ${sent(undefined)} ${sent(new Cookies())} ${read(store, ["b", "a"])} ${read(numbers, ["c"])} ${same}`;
}
