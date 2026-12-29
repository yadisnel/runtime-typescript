import { Uncloneable } from "./collections.ts";
// `WeakMap`, `WeakSet`, `WeakRef` and `FinalizationRegistry` (019 FR-005) over the weak cells of the collector (011
// FR-011). The value of a cell can hold the target of the cell and does not keep it alive.

import { Uncloneable } from "./collections.ts";
import {
  elementAt,
  type Handle,
  hashOf,
  weakCell,
  weakDeref,
  weakNotice,
  weakValue,
} from "./native.ts";
import { checkToken, checkWeak } from "./symbol_registry.ts";

/** The hash of a slot that never had an entry, and that of a slot whose entry is gone; that of a key is not negative. */
const FREE = -1;
const GONE = -2;
const FEWEST_SLOTS = 8;

/** The value of the cell of a key. */
class Held<K, V> {
  constructor(readonly key: K, public value: V) {}
}

/** The entries of a weak map or a weak set: an index of cells by the hash of their keys. */
class WeakTable<K extends WeakKey, V> extends Uncloneable {
  /** The hash of the key of each slot, `FREE` or `GONE`. There are as many as a power of two. */
  private hashes: number[] = [];
  private cells: (Handle | undefined)[] = [];
  /** How many slots are not free. */
  private used = 0;

  find<S>(key: S): Held<K, V> | undefined {
    const slot = this.slotOf(key);
    return slot < 0 ? undefined : this.heldAt(slot);
  }

  set(key: K, value: V): void {
    const held = this.find(key);
    if (held !== undefined) {
      held.value = value;
      return;
    }
    if ((this.used + 1) * 4 > this.hashes.length * 3) {
      this.grow();
    }
    this.enter(hashOf(key), weakCell(key, new Held<K, V>(key, value)));
  }

  delete<S>(key: S): boolean {
    const slot = this.slotOf(key);
    if (slot < 0) {
      return false;
    }
    this.empty(slot);
    return true;
  }

  /** The slot of `key`, or -1. */
  private slotOf<S>(key: S): number {
    if (this.used === 0) {
      return -1;
    }
    const hash = hashOf(key);
    const last = this.hashes.length - 1;
    for (let slot = hash & last;; slot = (slot + 1) & last) {
      const known = elementAt(this.hashes, slot);
      if (known === FREE) {
        return -1;
      }
      if (known !== hash) {
        continue;
      }
      const held = this.heldAt(slot);
      if (held === undefined) {
        this.empty(slot);
      } else if (isSame(held.key, key)) {
        return slot;
      }
    }
  }

  /** What the cell of a slot holds; `undefined` when its key died. */
  private heldAt(slot: number): Held<K, V> | undefined {
    const cell = elementAt(this.cells, slot);
    return cell === undefined ? undefined : weakValue<Held<K, V>>(cell);
  }

  private empty(slot: number): void {
    this.hashes[slot] = GONE;
    this.cells[slot] = undefined;
  }

  /** Makes the index again without the entries whose keys died, with room for as many as it has. */
  private grow(): void {
    const { hashes, cells } = this;
    const live: number[] = [];
    for (let slot = 0; slot < hashes.length; slot += 1) {
      if (this.heldAt(slot) !== undefined) {
        live.push(slot);
      }
    }
    let count = FEWEST_SLOTS;
    while (count * 3 < (live.length + 1) * 8) {
      count *= 2;
    }
    this.hashes = [];
    this.cells = [];
    this.used = 0;
    for (let slot = 0; slot < count; slot += 1) {
      this.hashes.push(FREE);
      this.cells.push(undefined);
    }
    for (const slot of live) {
      this.enter(elementAt(hashes, slot), elementAt(cells, slot));
    }
  }

  private enter(hash: number, cell: Handle | undefined): void {
    const last = this.hashes.length - 1;
    let slot = hash & last;
    while (elementAt(this.hashes, slot) !== FREE) {
      slot = (slot + 1) & last;
    }
    this.hashes[slot] = hash;
    this.cells[slot] = cell;
    this.used += 1;
  }
}

/** Whether two values, objects or symbols, are the same. */
function isSame<K, S>(one: K, other: K | S): boolean {
  return one === other;
}

export class WeakMap<K extends WeakKey, V> {
  readonly #table: WeakTable<K, V> = new WeakTable<K, V>();

  constructor(entries?: Iterable<readonly [K, V]> | null) {
    if (entries !== undefined && entries !== null) {
      for (const [key, value] of entries) {
        this.set(key, value);
      }
    }
  }

  get [Symbol.toStringTag](): string {
    return "WeakMap";
  }

  get<S>(key: S): V | undefined {
    return this.#table.find(key)?.value;
  }

  has<S>(key: S): boolean {
    return this.#table.find(key) !== undefined;
  }

  set(key: K, value: V): WeakMap<K, V> {
    checkWeak(key, "Invalid value used as weak map key");
    this.#table.set(key, value);
    return this;
  }

  delete<S>(key: S): boolean {
    return this.#table.delete(key);
  }
}

export class WeakSet<T extends WeakKey> {
  readonly #table: WeakTable<T, boolean> = new WeakTable<T, boolean>();

  constructor(values?: Iterable<T> | null) {
    if (values !== undefined && values !== null) {
      for (const value of values) {
        this.add(value);
      }
    }
  }

  get [Symbol.toStringTag](): string {
    return "WeakSet";
  }

  add(value: T): WeakSet<T> {
    checkWeak(value, "Invalid value used in weak set");
    this.#table.set(value, true);
    return this;
  }

  has<S>(value: S): boolean {
    return this.#table.find(value) !== undefined;
  }

  delete<S>(value: S): boolean {
    return this.#table.delete(value);
  }
}

/** The value of a cell that holds its target alone. */
class Target<T> {
  constructor(readonly target: T) {}
}

export class WeakRef<T extends WeakKey> {
  readonly #cell: Handle;

  constructor(target: T) {
    checkWeak(target, "WeakRef: invalid target");
    this.#cell = weakCell(target, new Target<T>(target));
    // The target stays until the task ends, as when it is read.
    this.deref();
  }

  get [Symbol.toStringTag](): string {
    return "WeakRef";
  }

  deref(): T | undefined {
    return weakDeref<Target<T>>(this.#cell)?.target;
  }
}

/** The value of the cell of an object to unregister others with, of any type. */
class Token {
  constructor(readonly target: unknown) {}
}

/** An object that a registry waits for. */
class Registration<T> {
  constructor(
    readonly cell: Handle,
    readonly held: T,
    /** The cell of the object to unregister it with. */
    readonly token: Handle | undefined,
  ) {}

  get isOver(): boolean {
    return weakValue<Handle>(this.cell) === undefined;
  }

  hasToken<S>(token: S): boolean {
    const own = this.token === undefined ? undefined : weakValue<Token>(this.token);
    return own !== undefined && own.target === token;
  }
}

export class FinalizationRegistry<T> {
  readonly #tell: (held: T) => void;
  readonly #notice: Handle;
  #waiting: Registration<T>[] = [];
  /** Those whose target died and that the callback was not called with. */
  #over: Registration<T>[] = [];
  /** The last call of the callback. */
  #called: Promise<void> | undefined;

  constructor(cleanupCallback: (held: T) => void) {
    this.#tell = cleanupCallback;
    this.#notice = weakNotice(() => {
      this.#clean();
    });
  }

  get [Symbol.toStringTag](): string {
    return "FinalizationRegistry";
  }

  register<S, U>(target: S, held: T, token?: U): void {
    checkWeak(target, "FinalizationRegistry.prototype.register: invalid target");
    checkToken(token);
    const given: unknown = target;
    if (given === held) {
      throw new TypeError("The held value of a 'FinalizationRegistry' must not be its target");
    }
    const cell = weakCell(target, this.#notice, this.#notice);
    const own = token === undefined ? undefined : weakCell(token, new Token(token));
    this.#waiting.push(new Registration<T>(cell, held, own));
  }

  unregister<S>(token: S): boolean {
    checkToken(token);
    const count = this.#waiting.length + this.#over.length;
    this.#waiting = this.#waiting.filter((one) => !one.hasToken(token));
    this.#over = this.#over.filter((one) => !one.hasToken(token));
    return this.#waiting.length + this.#over.length < count;
  }

  #clean(): void {
    const waiting: Registration<T>[] = [];
    for (const one of this.#waiting) {
      (one.isOver ? this.#over : waiting).push(one);
    }
    this.#waiting = waiting;
    // The callback may take others out, or put them in.
    for (let one = this.#over.shift(); one !== undefined; one = this.#over.shift()) {
      this.#called = this.#call(one.held);
    }
  }

  /** What the callback throws rejects the promise, which nothing handles: the others still get their call. */
  async #call(held: T): Promise<void> {
    this.#tell(held);
  }
}
