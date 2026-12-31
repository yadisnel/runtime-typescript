import { score078, type Item078 } from "./m078";

/** The records of module 79. */
export interface Item079 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind079 = "small" | "medium" | "large";

enum Level079 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score079(item: Item079): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score078({ id: item.id, name: item.name, tags } as Item078);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf079(value: number): Kind079 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store079<T extends Item079 = Item079> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level079 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score079(item), level: Level079.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 79: no item ${id}`;
    }
    return `${item.name} (${kindOf079(score079(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults079: Readonly<Item079> = { id: 79, name: "m079", tags: ["a", "b"] };
