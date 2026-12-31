import { score145, type Item145, Store145, defaults145 } from "./m145";

/** The records of module 146. */
export interface Item146 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind146 = "small" | "medium" | "large";

enum Level146 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score146(item: Item146): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score145({ id: item.id, name: item.name, tags } as Item145);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf146(value: number): Kind146 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store146<T extends Item146 = Item146> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level146 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score146(item), level: Level146.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 146: no item ${id}; ${new Store145().describe(defaults145.id)}`;
    }
    return `${item.name} (${kindOf146(score146(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults146: Readonly<Item146> = { id: 146, name: "m146", tags: ["a", "b"] };
