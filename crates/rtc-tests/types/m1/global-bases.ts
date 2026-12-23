// Classes that extend a global of the library: its instances, its statics and all its constructors.

class Lru<K, V> extends Map<K, V> {
  constructor(readonly limit: number, entries: [K, V][] = []) {
    super(entries);
  }
  override get(key: K): V | undefined {
    const found = super.get(key);
    return super.size > this.limit ? undefined : found;
  }
}
const cache = new Lru<string, number>(2, [["a", 1]]);
cache.get("a")?.toFixed();
cache.get(1);
cache.absent;
const asMap: Map<string, number> = cache;
const back: Lru<string, number> = asMap;
Lru.groupBy([1], (x) => x).get(1);

// The constructor of a class without its own is every one of the global's.
class Tally<T> extends Set<T> {
  twice(first: T, second: T): this {
    return this.add(first).add(second);
  }
}
new Tally<string>(["a"]).twice("a", "b").twice("c", "d").size;
new Tally([1]).has("a");
new Tally<string>([1]);
new Tally<string>(1);
class Deeper extends Tally<number> {}
new Deeper([1]).twice(1, 2);
new Deeper(["a"]);
class Day extends Date {
  weekend(): boolean {
    return this.getDay() % 6 === 0;
  }
}
new Day(2026, 1).weekend();
new Day("2026-01-01").weekend();
new Day({});
Day.now().toFixed();
Day.nothing;
class Moment extends Date {
  constructor() {
    super({});
  }
}

// What a subclass declares again must fit, and says `override`.
class Tags extends Set<string> {
  has(value: string): number {
    return value.length;
  }
}
class Sized extends Map<string, number> {
  override readonly size = 1;
  override gets(): void {}
}
class Measured extends Map<string, number> {
  override get size(): string {
    return "";
  }
}
class Grouped extends Map<string, number> {
  static override groupBy(): number {
    return 1;
  }
}

// The type arguments pick the constructor.
class Half extends Map<string> {}
class Loose extends Map {}
new Loose().set(1, "a");
new Loose([[1, 2]]);
class Weak extends WeakMap<string, string> {}
class Kept extends WeakMap<object, string> {}

// An abstract global.
class Count extends Iterator<number> {
  next(): IteratorResult<number, undefined> {
    return { done: true, value: undefined };
  }
}
for (const n of new Count()) n.toFixed();
new Count().toArray().length;
class Empty extends Iterator<string> {}
new Iterator();
const make: new () => unknown = Iterator;
class Parent extends Iterator<number> {
  next(): IteratorResult<number, undefined> {
    return super.next();
  }
}

// Other globals.
class List<T> extends Array<T> {
  first(): T | undefined {
    return this[0];
  }
}
const list = new List<number>();
list.push(1);
list.push("a");
list.first()?.toFixed();
class Task extends Promise<number> {}
new Task((resolve) => resolve(1)).then((n) => n.toFixed());
class Bus extends EventTarget {
  fire(): void {
    this.dispatchEvent(new Event("fired"));
  }
}
new Bus(1);
declare const held: Map<string, number> | string | Day;
if (held instanceof Lru) held.limit;
if (held instanceof Day) held.weekend();

// A value `new` does not take.
const one = 1;
class FromSymbol extends Symbol {}
class FromMath extends Math {}
class FromNumber extends one {}

// A class of the program hides the global.
{
  class Map {
    x = 1;
  }
  class Inner extends Map {}
  new Inner().x;
  new Inner().size;
}
export { back, Tags, Moment, Sized, Measured, Grouped, Half, Weak, Kept, Empty, make, Parent, FromSymbol, FromMath, FromNumber };
