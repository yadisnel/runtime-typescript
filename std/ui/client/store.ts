// An object whose properties are signals, in the browser.
import { Proxy, Reflect, type Traps } from "./dom.ts";
import { signal } from "./signals.ts";

export type SetStoreFunction<T extends object> = (change: (state: T) => void) => void;

type Key = string | symbol;

/** The signal of the list of the properties of an object. */
const KEYS = "[keys]";

/** Counts the changes of a property. */
class Changes {
  readonly read: () => number;
  readonly add: () => void;

  constructor() {
    const [count, setCount] = signal(0);
    this.read = count;
    this.add = () => setCount((before) => before + 1);
  }
}

export function store<T extends object>(initial: T): [state: T, set: SetStoreFunction<T>] {
  /** The object that takes the place of each one. */
  const known = new WeakMap<object, object>();
  let isChanging = false;

  const watched = (value: unknown): unknown => {
    const isPlain =
      typeof value === "object" &&
      value !== null &&
      (Array.isArray(value) || Object.getPrototypeOf(value) === Object.prototype);
    if (!isPlain) {
      return value;
    }
    const target = value as object;
    const same = known.get(target);
    if (same !== undefined) {
      return same;
    }
    const made = new Proxy(target, traps());
    known.set(target, made);
    // What is put in the store again is the same object.
    known.set(made, made);
    return made;
  };

  const traps = (): Traps => {
    const all = new Map<Key, Changes>();
    const of = (key: Key): Changes => {
      const same = all.get(key);
      if (same !== undefined) {
        return same;
      }
      const made = new Changes();
      all.set(key, made);
      return made;
    };
    const check = (): void => {
      if (!isChanging) {
        throw new TypeError("A store changes only inside its setter");
      }
    };
    return {
      get(target, key) {
        of(key).read();
        return watched(Reflect.get(target, key));
      },
      has(target, key) {
        of(key).read();
        return Reflect.has(target, key);
      },
      set(target, key, value) {
        check();
        const before = Reflect.get(target, key);
        const isNew = !Reflect.has(target, key);
        const keys = Reflect.ownKeys(target).length;
        const length = Array.isArray(target) ? target.length : 0;
        const isSet = Reflect.set(target, key, value);
        if (isNew || !Object.is(before, value)) {
          all.get(key)?.add();
        }
        if (Reflect.ownKeys(target).length !== keys) {
          all.get(KEYS)?.add();
        }
        if (Array.isArray(target) && target.length !== length) {
          if (key !== "length") {
            all.get("length")?.add();
          }
          for (let place = target.length; place < length; place += 1) {
            all.get(String(place))?.add();
          }
        }
        return isSet;
      },
      deleteProperty(target, key) {
        check();
        const isGone = Reflect.deleteProperty(target, key);
        all.get(key)?.add();
        all.get(KEYS)?.add();
        return isGone;
      },
      ownKeys(target) {
        of(KEYS).read();
        return Reflect.ownKeys(target);
      },
    };
  };

  const set = (change: (state: T) => void): void => {
    const was = isChanging;
    isChanging = true;
    try {
      change(watched(initial) as T);
    } finally {
      isChanging = was;
    }
  };
  return [watched(initial) as T, set];
}
