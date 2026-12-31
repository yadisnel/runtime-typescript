import { score000, type Item000 } from "./m000";
import { score002, type Item002, Store002, defaults002 } from "./m002";

/** The records of module 3. */
export interface Item003 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind003 = "small" | "medium" | "large";

enum Level003 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score003(item: Item003): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score000({ id: item.id, name: item.name, tags } as Item000);
  total += score002({ id: item.id, name: item.name, tags } as Item002);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf003(value: number): Kind003 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store003<T extends Item003 = Item003> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level003 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score003(item), level: Level003.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 3: no item ${id}; ${new Store002().describe(defaults002.id)}`;
    }
    return `${item.name} (${kindOf003(score003(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults003: Readonly<Item003> = { id: 3, name: "m003", tags: ["a", "b"] };
