const lines: string[] = [];

function note(...values: (string | number | boolean | undefined)[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

const show = <T>(set: ReadonlySet<T>): string => `{${[...set].join()}}`;

const small = new Set([3, 1]);
const large = new Set([1, 2, 3, 4]);
const other = new Set([4, 5]);
note(show(small.union(large)), show(large.union(small)));
note(show(small.intersection(large)), show(large.intersection(small)));
note(show(small.difference(large)), show(large.difference(small)), show(large.difference(other)));
note(show(small.symmetricDifference(large)), show(large.symmetricDifference(other)));
note(small.isSubsetOf(large), large.isSubsetOf(small), small.isSubsetOf(other), small.isSubsetOf(small));
note(small.isSupersetOf(large), large.isSupersetOf(small), large.isSupersetOf(other));
note(small.isDisjointFrom(large), small.isDisjointFrom(other), large.isDisjointFrom(other));

// Of other types: what the other set cannot have is not in it.
const words = new Set(["a", "b"]);
note(show(words.union(small)), show(words.difference(small)), words.isDisjointFrom(small));
const mixed = new Set<number | string>([1, "a", 9]);
note(show(mixed.intersection(words)), show(words.intersection(mixed)), show(mixed.difference(words)));

// A map is one too, with its keys.
const map = new Map([[1, "one"], [7, "seven"]]);
note(show(large.intersection(map)), show(large.union(map)), new Set([1]).isSubsetOf(map));

// And any object with a size, a `has` and the keys.
class Evens {
  asked = 0;
  closed = 0;

  constructor(readonly size: number) {}

  has(value: number): boolean {
    this.asked += 1;
    return value % 2 === 0;
  }

  keys(): Iterator<number> {
    let next = 0;
    return {
      next: (): IteratorResult<number> => {
        next += 2;
        return next > this.size * 2 ? { done: true, value: undefined } : { done: false, value: next };
      },
      return: (): IteratorResult<number> => {
        this.closed += 1;
        return { done: true, value: undefined };
      },
    };
  }
}

const evens = new Evens(10);
note(show(large.intersection(evens)), show(large.difference(evens)), evens.asked);
const few = new Evens(3);
note(show(large.intersection(few)), show(large.symmetricDifference(few)), show(large.union(few)));
note(large.isSupersetOf(few), few.closed, large.isDisjointFrom(few), few.closed, few.asked);
for (const size of [NaN, -1]) {
  try {
    large.union(new Evens(size));
  } catch (error) {
    note(error instanceof TypeError, error instanceof RangeError);
  }
}
note(show(large.union(new Evens(0.5))), show(new Set<string>().union(new Set<number>())));

// Seen through a wider type, a set answers for the values that it cannot have.
const wide: ReadonlySet<string | number> = words;
note(wide.has("a"), wide.has(1), wide.size, show(wide));
const names: ReadonlyMap<string | number, string> = map;
note(names.has(1), names.has("1"), names.get(7), names.get("7"));

export function run(): string {
  return lines.join("\n");
}
