import { score144, type Item144 } from "./m144";
import { score151, type Item151, Store151, defaults151 } from "./m151";

/** The records of module 152. */
export interface Item152 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind152 = "small" | "medium" | "large";

enum Level152 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score152(item: Item152): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score144({ id: item.id, name: item.name, tags } as Item144);
  total += score151({ id: item.id, name: item.name, tags } as Item151);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf152(value: number): Kind152 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store152<T extends Item152 = Item152> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level152 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score152(item), level: Level152.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 152: no item ${id}; ${new Store151().describe(defaults151.id)}`;
    }
    return `${item.name} (${kindOf152(score152(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults152: Readonly<Item152> = { id: 152, name: "m152", tags: ["a", "b"] };
