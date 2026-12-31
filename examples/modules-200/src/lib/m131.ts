import { score130, type Item130 } from "./m130";

/** The records of module 131. */
export interface Item131 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind131 = "small" | "medium" | "large";

enum Level131 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score131(item: Item131): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score130({ id: item.id, name: item.name, tags } as Item130);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf131(value: number): Kind131 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store131<T extends Item131 = Item131> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level131 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score131(item), level: Level131.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 131: no item ${id}`;
    }
    return `${item.name} (${kindOf131(score131(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults131: Readonly<Item131> = { id: 131, name: "m131", tags: ["a", "b"] };
