import { score013, type Item013, Store013, defaults013 } from "./m013";

/** The records of module 14. */
export interface Item014 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind014 = "small" | "medium" | "large";

enum Level014 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score014(item: Item014): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score013({ id: item.id, name: item.name, tags } as Item013);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf014(value: number): Kind014 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store014<T extends Item014 = Item014> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level014 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score014(item), level: Level014.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 14: no item ${id}; ${new Store013().describe(defaults013.id)}`;
    }
    return `${item.name} (${kindOf014(score014(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults014: Readonly<Item014> = { id: 14, name: "m014", tags: ["a", "b"] };
