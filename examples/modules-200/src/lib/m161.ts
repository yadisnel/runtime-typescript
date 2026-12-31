import { score035, type Item035 } from "./m035";
import { score160, type Item160, Store160, defaults160 } from "./m160";

/** The records of module 161. */
export interface Item161 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind161 = "small" | "medium" | "large";

enum Level161 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score161(item: Item161): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score035({ id: item.id, name: item.name, tags } as Item035);
  total += score160({ id: item.id, name: item.name, tags } as Item160);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf161(value: number): Kind161 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store161<T extends Item161 = Item161> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level161 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score161(item), level: Level161.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 161: no item ${id}; ${new Store160().describe(defaults160.id)}`;
    }
    return `${item.name} (${kindOf161(score161(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults161: Readonly<Item161> = { id: 161, name: "m161", tags: ["a", "b"] };
