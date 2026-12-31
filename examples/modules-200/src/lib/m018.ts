import { score003, type Item003 } from "./m003";
import { score004, type Item004 } from "./m004";
import { score017, type Item017, Store017, defaults017 } from "./m017";

/** The records of module 18. */
export interface Item018 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind018 = "small" | "medium" | "large";

enum Level018 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score018(item: Item018): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score003({ id: item.id, name: item.name, tags } as Item003);
  total += score004({ id: item.id, name: item.name, tags } as Item004);
  total += score017({ id: item.id, name: item.name, tags } as Item017);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf018(value: number): Kind018 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store018<T extends Item018 = Item018> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level018 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score018(item), level: Level018.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 18: no item ${id}; ${new Store017().describe(defaults017.id)}`;
    }
    return `${item.name} (${kindOf018(score018(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults018: Readonly<Item018> = { id: 18, name: "m018", tags: ["a", "b"] };
