import { score036, type Item036 } from "./m036";
import { score171, type Item171, Store171, defaults171 } from "./m171";

/** The records of module 172. */
export interface Item172 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind172 = "small" | "medium" | "large";

enum Level172 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score172(item: Item172): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score036({ id: item.id, name: item.name, tags } as Item036);
  total += score171({ id: item.id, name: item.name, tags } as Item171);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf172(value: number): Kind172 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store172<T extends Item172 = Item172> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level172 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score172(item), level: Level172.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 172: no item ${id}; ${new Store171().describe(defaults171.id)}`;
    }
    return `${item.name} (${kindOf172(score172(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults172: Readonly<Item172> = { id: 172, name: "m172", tags: ["a", "b"] };
