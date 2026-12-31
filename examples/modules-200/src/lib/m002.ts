import { score001, type Item001, Store001, defaults001 } from "./m001";

/** The records of module 2. */
export interface Item002 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind002 = "small" | "medium" | "large";

enum Level002 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score002(item: Item002): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score001({ id: item.id, name: item.name, tags } as Item001);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf002(value: number): Kind002 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store002<T extends Item002 = Item002> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level002 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score002(item), level: Level002.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 2: no item ${id}; ${new Store001().describe(defaults001.id)}`;
    }
    return `${item.name} (${kindOf002(score002(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults002: Readonly<Item002> = { id: 2, name: "m002", tags: ["a", "b"] };
