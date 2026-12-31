import { score092, type Item092 } from "./m092";

/** The records of module 93. */
export interface Item093 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind093 = "small" | "medium" | "large";

enum Level093 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score093(item: Item093): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score092({ id: item.id, name: item.name, tags } as Item092);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf093(value: number): Kind093 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store093<T extends Item093 = Item093> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level093 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score093(item), level: Level093.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 93: no item ${id}`;
    }
    return `${item.name} (${kindOf093(score093(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults093: Readonly<Item093> = { id: 93, name: "m093", tags: ["a", "b"] };
