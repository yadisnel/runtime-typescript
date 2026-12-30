// A validator reads the getters of the objects of a class (048), and their lists of integers in a program that calls the
// members of a list through an interface.
import { is } from "rt:validate";

class Basket {
  readonly places: i64[] = [1, 2];
  readonly #items: string[];

  constructor(items: string[]) {
    this.#items = items;
  }

  get size(): number {
    return this.#items.length;
  }

  get half(): number | null {
    return this.#items.length === 0 ? null : this.#items.length / 2;
  }
}

/** What only a type guard reads. */
class Crate {
  get weight(): number {
    return 7;
  }
}

function isHeavy(value: unknown): value is { weight: number } {
  return value instanceof Crate;
}

interface Sized {
  size: number;
}

interface Row {
  at(place: number): number | undefined;
}

export function run(): string {
  const values: unknown[] = [new Basket(["a", "b"]), { size: 3 }, { size: "3" }, {}, JSON.parse('{"size": 1}')];
  const found = values.map((value) => is<Sized>(value) ? value.size : "no");
  const halves = [new Basket([]), new Basket(["a"])].map((value: unknown) => is<{ half: number }>(value));
  const places = [new Basket([])].map((value: unknown) => is<{ places: number[] }>(value));
  const row: Row = [3, 4];
  const crate: unknown = new Crate();
  const weight = isHeavy(crate) ? crate.weight : 0;
  return `${found.join()} ${halves.join()} ${places.join()} ${row.at(-1)} ${weight}`;
}
