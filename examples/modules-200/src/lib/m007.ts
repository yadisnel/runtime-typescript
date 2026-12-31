import { score000, type Item000 } from "./m000";
import { score003, type Item003 } from "./m003";
import { score006, type Item006, Store006, defaults006 } from "./m006";

/** The records of module 7. */
export interface Item007 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind007 = "small" | "medium" | "large";

enum Level007 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score007(item: Item007): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score000({ id: item.id, name: item.name, tags } as Item000);
  total += score003({ id: item.id, name: item.name, tags } as Item003);
  total += score006({ id: item.id, name: item.name, tags } as Item006);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf007(value: number): Kind007 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store007<T extends Item007 = Item007> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level007 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score007(item), level: Level007.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 7: no item ${id}; ${new Store006().describe(defaults006.id)}`;
    }
    return `${item.name} (${kindOf007(score007(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults007: Readonly<Item007> = { id: 7, name: "m007", tags: ["a", "b"] };
