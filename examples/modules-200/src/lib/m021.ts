import { score020, type Item020, Store020, defaults020 } from "./m020";

/** The records of module 21. */
export interface Item021 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind021 = "small" | "medium" | "large";

enum Level021 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score021(item: Item021): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score020({ id: item.id, name: item.name, tags } as Item020);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf021(value: number): Kind021 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store021<T extends Item021 = Item021> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level021 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score021(item), level: Level021.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 21: no item ${id}; ${new Store020().describe(defaults020.id)}`;
    }
    return `${item.name} (${kindOf021(score021(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults021: Readonly<Item021> = { id: 21, name: "m021", tags: ["a", "b"] };
