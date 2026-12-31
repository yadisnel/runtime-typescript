// What an island of `rt dev` keeps when its code changes: the values of its signals and of its stores
// (`contracts/client-runtime.md`). `rtc-client` writes the calls of `kept` and `keptState`.
import type { DomElement } from "./dom.ts";
import { onCleanup, own, within } from "./signals.ts";

type Read = () => unknown;
type Pair<T> = [get: () => T, set: (value: T | ((previous: T) => T)) => void];

/** A copy of the lists and the plain objects of `value`: those of a store give what takes their place. */
function copied(value: unknown, known: Map<object, unknown>): unknown {
  if (typeof value !== "object" || value === null) {
    return value;
  }
  const same = known.get(value);
  if (same !== undefined) {
    return same;
  }
  if (Array.isArray(value)) {
    const list: unknown[] = [];
    known.set(value, list);
    for (const one of value) {
      list.push(copied(one, known));
    }
    return list;
  }
  if (Object.getPrototypeOf(value) !== Object.prototype) {
    return value;
  }
  const made: Record<string, unknown> = {};
  known.set(value, made);
  for (const [key, one] of Object.entries(value)) {
    made[key] = copied(one, known);
  }
  return made;
}

/** The values of the signals of an island by their names, in the order in which it makes them. */
class Values {
  readonly #before: Map<string, unknown[]>;
  readonly #now = new Map<string, Read[]>();

  constructor(before: Map<string, unknown[]>) {
    this.#before = before;
  }

  /** The value that the signal had, in a list; an empty one when it is new. */
  take(name: string): unknown[] {
    return this.#before.get(name)?.splice(0, 1) ?? [];
  }

  /** Remembers how to read a signal until its owner ends. */
  add(name: string, read: Read): void {
    const all = this.#now.get(name) ?? [];
    this.#now.set(name, all);
    all.push(read);
    onCleanup(() => {
      all.splice(all.indexOf(read), 1);
    });
  }

  /** What a component makes from now on is new. */
  settle(): void {
    this.#before.clear();
  }

  read(): Map<string, unknown[]> {
    const known = new Map<object, unknown>();
    const values = [...this.#now].map(([name, all]): [string, unknown[]] => [
      name,
      all.map((read) => copied(read(), known)),
    ]);
    return new Map(values);
  }
}

/** What the signals of an island find its values by. */
const VALUES = {};
const islands = new WeakMap<DomElement, Values>();
/** The signals of the modules, which every island of the page has. */
const shared = new Map<string, Read>();

/** The value that `name` had before its code changed, in a list; from now on it is what `read` gives. */
function before(name: string, isShared: boolean, read: Read): unknown[] {
  if (isShared) {
    const last = shared.get(name);
    shared.set(name, read);
    return last === undefined ? [] : [copied(last(), new Map())];
  }
  const values = own().given(VALUES);
  if (!(values instanceof Values)) {
    return [];
  }
  const taken = values.take(name);
  values.add(name, read);
  return taken;
}

/** A signal with the value that the one called `name` had. */
export function kept<T>(name: string, made: Pair<T>, isShared = false): Pair<T> {
  const [get, set] = made;
  for (const value of before(name, isShared, get)) {
    set(() => value as T);
  }
  return made;
}

/** The first value of the store `name`: what the one before had. */
export function keptState<T extends object>(name: string, initial: T, isShared = false): T {
  let state = initial;
  for (const value of before(name, isShared, () => state)) {
    state = value as T;
  }
  return state;
}

/** The values of the signals of the island `node`. */
export function valuesOf(node: DomElement): Map<string, unknown[]> {
  return islands.get(node)?.read() ?? new Map();
}

/** Runs `render`, whose signals begin with the values of `first`. */
export function keeping(node: DomElement, first: Map<string, unknown[]>, render: () => void): void {
  const values = new Values(first);
  islands.set(node, values);
  within(VALUES, values, render);
  values.settle();
}
