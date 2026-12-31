import { score035, type Item035, Store035, defaults035 } from "./m035";

/** The records of module 36. */
export interface Item036 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind036 = "small" | "medium" | "large";

enum Level036 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score036(item: Item036): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score035({ id: item.id, name: item.name, tags } as Item035);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf036(value: number): Kind036 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store036<T extends Item036 = Item036> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level036 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score036(item), level: Level036.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 36: no item ${id}; ${new Store035().describe(defaults035.id)}`;
    }
    return `${item.name} (${kindOf036(score036(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults036: Readonly<Item036> = { id: 36, name: "m036", tags: ["a", "b"] };
