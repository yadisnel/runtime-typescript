import { elementAt } from "../native.ts";
import { checkUnchanged } from "./bounds.ts";
import { FromLast, Table } from "./table.ts";

/**
 * A set by the value of what it has: two objects with the same properties are one.
 * @example
 * ```ts
 * const left = new HashSet(["a", "b"]);
 * const right = new HashSet(["b", "c"]);
 * console.log(left.intersection(right).has("b")); // true
 * console.log(left.union(right).size); // 3
 * ```
 */
export class HashSet<T> extends Table<T> {
  constructor(values?: Iterable<T>) {
    super();
    if (values !== undefined) {
      for (const v of values) {
        this.add(v);
      }
    }
  }

  /** Adds `v`, and says whether the set did not have it. */
  add(v: T): boolean {
    const hash = this.hashOfNew(v);
    const isNew = this.search(v, hash) < 0;
    if (isNew) {
      this.append(v, hash);
    }
    return isNew;
  }

  has(v: T): boolean {
    return this.search(v, this.hashOf(v)) >= 0;
  }

  /** Takes out `v`, and says whether the set had it. */
  delete(v: T): boolean {
    const place = this.search(v, this.hashOf(v));
    if (place < 0) {
      return false;
    }
    this.takeOut(place);
    return true;
  }

  clear(): void {
    this.takeOutAll();
  }

  union(o: HashSet<T>): HashSet<T> {
    const out = new HashSet<T>();
    out.makeRoom(this.size + o.size);
    this.each((v) => out.add(v));
    o.each((v) => out.add(v));
    return out;
  }

  intersection(o: HashSet<T>): HashSet<T> {
    return this.where((v) => o.has(v));
  }

  /** The values of this set that `o` does not have. */
  difference(o: HashSet<T>): HashSet<T> {
    return this.where((v) => !o.has(v));
  }

  isSubsetOf(o: HashSet<T>): boolean {
    for (let place: i64 = 0; place < this.size; place += 1) {
      if (!o.has(elementAt(this.items, place))) {
        return false;
      }
    }
    return true;
  }

  values(): IteratorObject<T> {
    return this.walk();
  }

  /** Keeps the values that `pred` accepts. */
  retain(pred: (v: T) => boolean): void {
    for (let place = this.size - 1; place >= 0; place -= 1) {
      const size = this.size;
      const isKept = pred(elementAt(this.items, place));
      checkUnchanged(this.size === size);
      if (!isKept) {
        this.takeOut(place);
      }
    }
  }

  /** The elements, in the order of a walk, for `JSON.stringify` and `rt:json`. */
  toJSON(): T[] {
    return [...this];
  }

  [Symbol.iterator](): Iterator<T> {
    return this.walk();
  }

  protected value$(at: i64): T {
    return elementAt(this.items, at);
  }

  private walk(): FromLast<T> {
    return new FromLast(() => this.size, (place) => elementAt(this.items, place));
  }

  private each(f: (v: T) => void): void {
    for (let place: i64 = 0; place < this.size; place += 1) {
      f(elementAt(this.items, place));
    }
  }

  private where(isKept: (v: T) => boolean): HashSet<T> {
    const out = new HashSet<T>();
    this.each((v) => {
      if (isKept(v)) {
        out.add(v);
      }
    });
    return out;
  }
}
