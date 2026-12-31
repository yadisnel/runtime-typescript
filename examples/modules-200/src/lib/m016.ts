import { score015, type Item015, Store015, defaults015 } from "./m015";

/** The records of module 16. */
export interface Item016 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind016 = "small" | "medium" | "large";

enum Level016 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score016(item: Item016): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score015({ id: item.id, name: item.name, tags } as Item015);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf016(value: number): Kind016 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store016<T extends Item016 = Item016> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level016 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score016(item), level: Level016.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 16: no item ${id}; ${new Store015().describe(defaults015.id)}`;
    }
    return `${item.name} (${kindOf016(score016(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults016: Readonly<Item016> = { id: 16, name: "m016", tags: ["a", "b"] };
