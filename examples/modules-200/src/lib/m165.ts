import { score042, type Item042 } from "./m042";
import { score112, type Item112 } from "./m112";
import { score164, type Item164, Store164, defaults164 } from "./m164";

/** The records of module 165. */
export interface Item165 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind165 = "small" | "medium" | "large";

enum Level165 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score165(item: Item165): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score042({ id: item.id, name: item.name, tags } as Item042);
  total += score112({ id: item.id, name: item.name, tags } as Item112);
  total += score164({ id: item.id, name: item.name, tags } as Item164);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf165(value: number): Kind165 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store165<T extends Item165 = Item165> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level165 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score165(item), level: Level165.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 165: no item ${id}; ${new Store164().describe(defaults164.id)}`;
    }
    return `${item.name} (${kindOf165(score165(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults165: Readonly<Item165> = { id: 165, name: "m165", tags: ["a", "b"] };
