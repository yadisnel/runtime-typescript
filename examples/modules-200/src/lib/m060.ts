import { score059, type Item059, Store059, defaults059 } from "./m059";

/** The records of module 60. */
export interface Item060 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind060 = "small" | "medium" | "large";

enum Level060 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score060(item: Item060): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score059({ id: item.id, name: item.name, tags } as Item059);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf060(value: number): Kind060 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store060<T extends Item060 = Item060> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level060 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score060(item), level: Level060.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 60: no item ${id}; ${new Store059().describe(defaults059.id)}`;
    }
    return `${item.name} (${kindOf060(score060(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults060: Readonly<Item060> = { id: 60, name: "m060", tags: ["a", "b"] };
