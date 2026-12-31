import { score032, type Item032 } from "./m032";
import { score172, type Item172, Store172, defaults172 } from "./m172";

/** The records of module 173. */
export interface Item173 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind173 = "small" | "medium" | "large";

enum Level173 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score173(item: Item173): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score032({ id: item.id, name: item.name, tags } as Item032);
  total += score172({ id: item.id, name: item.name, tags } as Item172);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf173(value: number): Kind173 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store173<T extends Item173 = Item173> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level173 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score173(item), level: Level173.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 173: no item ${id}; ${new Store172().describe(defaults172.id)}`;
    }
    return `${item.name} (${kindOf173(score173(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults173: Readonly<Item173> = { id: 173, name: "m173", tags: ["a", "b"] };
