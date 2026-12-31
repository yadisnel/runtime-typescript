import { score073, type Item073, Store073, defaults073 } from "./m073";

/** The records of module 74. */
export interface Item074 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind074 = "small" | "medium" | "large";

enum Level074 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score074(item: Item074): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score073({ id: item.id, name: item.name, tags } as Item073);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf074(value: number): Kind074 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store074<T extends Item074 = Item074> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level074 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score074(item), level: Level074.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 74: no item ${id}; ${new Store073().describe(defaults073.id)}`;
    }
    return `${item.name} (${kindOf074(score074(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults074: Readonly<Item074> = { id: 74, name: "m074", tags: ["a", "b"] };
