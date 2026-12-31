import { score006, type Item006 } from "./m006";
import { score011, type Item011, Store011, defaults011 } from "./m011";

/** The records of module 12. */
export interface Item012 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind012 = "small" | "medium" | "large";

enum Level012 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score012(item: Item012): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score006({ id: item.id, name: item.name, tags } as Item006);
  total += score011({ id: item.id, name: item.name, tags } as Item011);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf012(value: number): Kind012 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store012<T extends Item012 = Item012> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level012 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score012(item), level: Level012.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 12: no item ${id}; ${new Store011().describe(defaults011.id)}`;
    }
    return `${item.name} (${kindOf012(score012(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults012: Readonly<Item012> = { id: 12, name: "m012", tags: ["a", "b"] };
