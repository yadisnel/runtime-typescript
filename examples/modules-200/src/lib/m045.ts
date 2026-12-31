import { score044, type Item044 } from "./m044";

/** The records of module 45. */
export interface Item045 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind045 = "small" | "medium" | "large";

enum Level045 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score045(item: Item045): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score044({ id: item.id, name: item.name, tags } as Item044);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf045(value: number): Kind045 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store045<T extends Item045 = Item045> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level045 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score045(item), level: Level045.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 45: no item ${id}`;
    }
    return `${item.name} (${kindOf045(score045(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults045: Readonly<Item045> = { id: 45, name: "m045", tags: ["a", "b"] };
