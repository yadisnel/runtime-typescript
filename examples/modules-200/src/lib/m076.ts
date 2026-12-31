import { score027, type Item027 } from "./m027";
import { score066, type Item066 } from "./m066";
import { score075, type Item075, Store075, defaults075 } from "./m075";

/** The records of module 76. */
export interface Item076 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind076 = "small" | "medium" | "large";

enum Level076 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score076(item: Item076): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score027({ id: item.id, name: item.name, tags } as Item027);
  total += score066({ id: item.id, name: item.name, tags } as Item066);
  total += score075({ id: item.id, name: item.name, tags } as Item075);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf076(value: number): Kind076 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store076<T extends Item076 = Item076> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level076 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score076(item), level: Level076.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 76: no item ${id}; ${new Store075().describe(defaults075.id)}`;
    }
    return `${item.name} (${kindOf076(score076(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults076: Readonly<Item076> = { id: 76, name: "m076", tags: ["a", "b"] };
