import { score077, type Item077, Store077, defaults077 } from "./m077";

/** The records of module 78. */
export interface Item078 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind078 = "small" | "medium" | "large";

enum Level078 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score078(item: Item078): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score077({ id: item.id, name: item.name, tags } as Item077);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf078(value: number): Kind078 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store078<T extends Item078 = Item078> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level078 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score078(item), level: Level078.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 78: no item ${id}; ${new Store077().describe(defaults077.id)}`;
    }
    return `${item.name} (${kindOf078(score078(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults078: Readonly<Item078> = { id: 78, name: "m078", tags: ["a", "b"] };
