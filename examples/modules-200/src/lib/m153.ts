import { score084, type Item084 } from "./m084";
import { score152, type Item152, Store152, defaults152 } from "./m152";

/** The records of module 153. */
export interface Item153 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind153 = "small" | "medium" | "large";

enum Level153 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score153(item: Item153): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score084({ id: item.id, name: item.name, tags } as Item084);
  total += score152({ id: item.id, name: item.name, tags } as Item152);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf153(value: number): Kind153 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store153<T extends Item153 = Item153> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level153 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score153(item), level: Level153.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 153: no item ${id}; ${new Store152().describe(defaults152.id)}`;
    }
    return `${item.name} (${kindOf153(score153(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults153: Readonly<Item153> = { id: 153, name: "m153", tags: ["a", "b"] };
