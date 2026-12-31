import { score027, type Item027 } from "./m027";

/** The records of module 28. */
export interface Item028 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind028 = "small" | "medium" | "large";

enum Level028 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score028(item: Item028): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score027({ id: item.id, name: item.name, tags } as Item027);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf028(value: number): Kind028 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store028<T extends Item028 = Item028> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level028 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score028(item), level: Level028.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 28: no item ${id}`;
    }
    return `${item.name} (${kindOf028(score028(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults028: Readonly<Item028> = { id: 28, name: "m028", tags: ["a", "b"] };
