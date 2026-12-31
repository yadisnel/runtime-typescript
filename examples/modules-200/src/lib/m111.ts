import { score110, type Item110, Store110, defaults110 } from "./m110";

/** The records of module 111. */
export interface Item111 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind111 = "small" | "medium" | "large";

enum Level111 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score111(item: Item111): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score110({ id: item.id, name: item.name, tags } as Item110);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf111(value: number): Kind111 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store111<T extends Item111 = Item111> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level111 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score111(item), level: Level111.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 111: no item ${id}; ${new Store110().describe(defaults110.id)}`;
    }
    return `${item.name} (${kindOf111(score111(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults111: Readonly<Item111> = { id: 111, name: "m111", tags: ["a", "b"] };
