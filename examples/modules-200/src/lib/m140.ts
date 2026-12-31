import { score138, type Item138 } from "./m138";
import { score139, type Item139, Store139, defaults139 } from "./m139";

/** The records of module 140. */
export interface Item140 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind140 = "small" | "medium" | "large";

enum Level140 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score140(item: Item140): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score138({ id: item.id, name: item.name, tags } as Item138);
  total += score139({ id: item.id, name: item.name, tags } as Item139);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf140(value: number): Kind140 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store140<T extends Item140 = Item140> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level140 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score140(item), level: Level140.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 140: no item ${id}; ${new Store139().describe(defaults139.id)}`;
    }
    return `${item.name} (${kindOf140(score140(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults140: Readonly<Item140> = { id: 140, name: "m140", tags: ["a", "b"] };
