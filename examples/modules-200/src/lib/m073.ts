import { score033, type Item033 } from "./m033";
import { score072, type Item072, Store072, defaults072 } from "./m072";

/** The records of module 73. */
export interface Item073 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind073 = "small" | "medium" | "large";

enum Level073 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score073(item: Item073): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score033({ id: item.id, name: item.name, tags } as Item033);
  total += score072({ id: item.id, name: item.name, tags } as Item072);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf073(value: number): Kind073 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store073<T extends Item073 = Item073> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level073 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score073(item), level: Level073.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 73: no item ${id}; ${new Store072().describe(defaults072.id)}`;
    }
    return `${item.name} (${kindOf073(score073(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults073: Readonly<Item073> = { id: 73, name: "m073", tags: ["a", "b"] };
