import { score001, type Item001 } from "./m001";
import { score023, type Item023 } from "./m023";
import { score030, type Item030, Store030, defaults030 } from "./m030";

/** The records of module 31. */
export interface Item031 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind031 = "small" | "medium" | "large";

enum Level031 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score031(item: Item031): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score001({ id: item.id, name: item.name, tags } as Item001);
  total += score023({ id: item.id, name: item.name, tags } as Item023);
  total += score030({ id: item.id, name: item.name, tags } as Item030);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf031(value: number): Kind031 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store031<T extends Item031 = Item031> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level031 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score031(item), level: Level031.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 31: no item ${id}; ${new Store030().describe(defaults030.id)}`;
    }
    return `${item.name} (${kindOf031(score031(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults031: Readonly<Item031> = { id: 31, name: "m031", tags: ["a", "b"] };
