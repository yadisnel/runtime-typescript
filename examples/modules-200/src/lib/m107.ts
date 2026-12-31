import { score048, type Item048 } from "./m048";
import { score106, type Item106, Store106, defaults106 } from "./m106";

/** The records of module 107. */
export interface Item107 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind107 = "small" | "medium" | "large";

enum Level107 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score107(item: Item107): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score048({ id: item.id, name: item.name, tags } as Item048);
  total += score106({ id: item.id, name: item.name, tags } as Item106);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf107(value: number): Kind107 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store107<T extends Item107 = Item107> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level107 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score107(item), level: Level107.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 107: no item ${id}; ${new Store106().describe(defaults106.id)}`;
    }
    return `${item.name} (${kindOf107(score107(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults107: Readonly<Item107> = { id: 107, name: "m107", tags: ["a", "b"] };
