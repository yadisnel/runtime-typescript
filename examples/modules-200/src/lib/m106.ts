import { score105, type Item105, Store105, defaults105 } from "./m105";

/** The records of module 106. */
export interface Item106 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind106 = "small" | "medium" | "large";

enum Level106 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score106(item: Item106): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score105({ id: item.id, name: item.name, tags } as Item105);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf106(value: number): Kind106 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store106<T extends Item106 = Item106> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level106 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score106(item), level: Level106.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 106: no item ${id}; ${new Store105().describe(defaults105.id)}`;
    }
    return `${item.name} (${kindOf106(score106(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults106: Readonly<Item106> = { id: 106, name: "m106", tags: ["a", "b"] };
