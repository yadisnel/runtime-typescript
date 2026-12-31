import { score061, type Item061, Store061, defaults061 } from "./m061";

/** The records of module 62. */
export interface Item062 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind062 = "small" | "medium" | "large";

enum Level062 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score062(item: Item062): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score061({ id: item.id, name: item.name, tags } as Item061);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf062(value: number): Kind062 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store062<T extends Item062 = Item062> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level062 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score062(item), level: Level062.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 62: no item ${id}; ${new Store061().describe(defaults061.id)}`;
    }
    return `${item.name} (${kindOf062(score062(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults062: Readonly<Item062> = { id: 62, name: "m062", tags: ["a", "b"] };
