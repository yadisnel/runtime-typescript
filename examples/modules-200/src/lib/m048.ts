import { score022, type Item022 } from "./m022";
import { score047, type Item047, Store047, defaults047 } from "./m047";

/** The records of module 48. */
export interface Item048 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind048 = "small" | "medium" | "large";

enum Level048 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score048(item: Item048): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score022({ id: item.id, name: item.name, tags } as Item022);
  total += score047({ id: item.id, name: item.name, tags } as Item047);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf048(value: number): Kind048 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store048<T extends Item048 = Item048> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level048 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score048(item), level: Level048.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 48: no item ${id}; ${new Store047().describe(defaults047.id)}`;
    }
    return `${item.name} (${kindOf048(score048(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults048: Readonly<Item048> = { id: 48, name: "m048", tags: ["a", "b"] };
