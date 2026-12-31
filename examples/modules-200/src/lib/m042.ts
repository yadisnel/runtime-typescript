import { score041, type Item041, Store041, defaults041 } from "./m041";

/** The records of module 42. */
export interface Item042 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind042 = "small" | "medium" | "large";

enum Level042 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score042(item: Item042): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score041({ id: item.id, name: item.name, tags } as Item041);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf042(value: number): Kind042 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store042<T extends Item042 = Item042> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level042 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score042(item), level: Level042.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 42: no item ${id}; ${new Store041().describe(defaults041.id)}`;
    }
    return `${item.name} (${kindOf042(score042(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults042: Readonly<Item042> = { id: 42, name: "m042", tags: ["a", "b"] };
