import { score020, type Item020 } from "./m020";
import { score025, type Item025 } from "./m025";

/** The records of module 26. */
export interface Item026 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind026 = "small" | "medium" | "large";

enum Level026 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score026(item: Item026): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score020({ id: item.id, name: item.name, tags } as Item020);
  total += score025({ id: item.id, name: item.name, tags } as Item025);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf026(value: number): Kind026 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store026<T extends Item026 = Item026> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level026 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score026(item), level: Level026.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 26: no item ${id}`;
    }
    return `${item.name} (${kindOf026(score026(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults026: Readonly<Item026> = { id: 26, name: "m026", tags: ["a", "b"] };
