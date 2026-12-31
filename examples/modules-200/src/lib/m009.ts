import { score003, type Item003 } from "./m003";
import { score008, type Item008, Store008, defaults008 } from "./m008";

/** The records of module 9. */
export interface Item009 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind009 = "small" | "medium" | "large";

enum Level009 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score009(item: Item009): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score003({ id: item.id, name: item.name, tags } as Item003);
  total += score008({ id: item.id, name: item.name, tags } as Item008);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf009(value: number): Kind009 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store009<T extends Item009 = Item009> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level009 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score009(item), level: Level009.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 9: no item ${id}; ${new Store008().describe(defaults008.id)}`;
    }
    return `${item.name} (${kindOf009(score009(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults009: Readonly<Item009> = { id: 9, name: "m009", tags: ["a", "b"] };
