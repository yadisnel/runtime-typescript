import { score021, type Item021, Store021, defaults021 } from "./m021";

/** The records of module 22. */
export interface Item022 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind022 = "small" | "medium" | "large";

enum Level022 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score022(item: Item022): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score021({ id: item.id, name: item.name, tags } as Item021);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf022(value: number): Kind022 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store022<T extends Item022 = Item022> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level022 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score022(item), level: Level022.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 22: no item ${id}; ${new Store021().describe(defaults021.id)}`;
    }
    return `${item.name} (${kindOf022(score022(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults022: Readonly<Item022> = { id: 22, name: "m022", tags: ["a", "b"] };
