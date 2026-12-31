import { score064, type Item064, Store064, defaults064 } from "./m064";

/** The records of module 65. */
export interface Item065 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind065 = "small" | "medium" | "large";

enum Level065 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score065(item: Item065): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score064({ id: item.id, name: item.name, tags } as Item064);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf065(value: number): Kind065 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store065<T extends Item065 = Item065> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level065 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score065(item), level: Level065.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 65: no item ${id}; ${new Store064().describe(defaults064.id)}`;
    }
    return `${item.name} (${kindOf065(score065(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults065: Readonly<Item065> = { id: 65, name: "m065", tags: ["a", "b"] };
