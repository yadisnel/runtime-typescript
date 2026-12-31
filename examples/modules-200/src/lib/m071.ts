import { score023, type Item023 } from "./m023";
import { score058, type Item058 } from "./m058";
import { score070, type Item070, Store070, defaults070 } from "./m070";

/** The records of module 71. */
export interface Item071 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind071 = "small" | "medium" | "large";

enum Level071 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score071(item: Item071): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score023({ id: item.id, name: item.name, tags } as Item023);
  total += score058({ id: item.id, name: item.name, tags } as Item058);
  total += score070({ id: item.id, name: item.name, tags } as Item070);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf071(value: number): Kind071 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store071<T extends Item071 = Item071> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level071 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score071(item), level: Level071.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 71: no item ${id}; ${new Store070().describe(defaults070.id)}`;
    }
    return `${item.name} (${kindOf071(score071(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults071: Readonly<Item071> = { id: 71, name: "m071", tags: ["a", "b"] };
