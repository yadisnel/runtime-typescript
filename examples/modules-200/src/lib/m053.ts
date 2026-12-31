import { score052, type Item052, Store052, defaults052 } from "./m052";

/** The records of module 53. */
export interface Item053 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind053 = "small" | "medium" | "large";

enum Level053 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score053(item: Item053): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score052({ id: item.id, name: item.name, tags } as Item052);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf053(value: number): Kind053 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store053<T extends Item053 = Item053> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level053 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score053(item), level: Level053.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 53: no item ${id}; ${new Store052().describe(defaults052.id)}`;
    }
    return `${item.name} (${kindOf053(score053(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults053: Readonly<Item053> = { id: 53, name: "m053", tags: ["a", "b"] };
