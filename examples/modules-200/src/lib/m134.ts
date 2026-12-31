import { score024, type Item024 } from "./m024";
import { score034, type Item034 } from "./m034";
import { score133, type Item133, Store133, defaults133 } from "./m133";

/** The records of module 134. */
export interface Item134 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind134 = "small" | "medium" | "large";

enum Level134 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score134(item: Item134): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score024({ id: item.id, name: item.name, tags } as Item024);
  total += score034({ id: item.id, name: item.name, tags } as Item034);
  total += score133({ id: item.id, name: item.name, tags } as Item133);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf134(value: number): Kind134 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store134<T extends Item134 = Item134> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level134 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score134(item), level: Level134.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 134: no item ${id}; ${new Store133().describe(defaults133.id)}`;
    }
    return `${item.name} (${kindOf134(score134(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults134: Readonly<Item134> = { id: 134, name: "m134", tags: ["a", "b"] };
