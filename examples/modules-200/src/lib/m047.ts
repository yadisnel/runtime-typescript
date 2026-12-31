import { score046, type Item046 } from "./m046";

/** The records of module 47. */
export interface Item047 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind047 = "small" | "medium" | "large";

enum Level047 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score047(item: Item047): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score046({ id: item.id, name: item.name, tags } as Item046);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf047(value: number): Kind047 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store047<T extends Item047 = Item047> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level047 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score047(item), level: Level047.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 47: no item ${id}`;
    }
    return `${item.name} (${kindOf047(score047(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults047: Readonly<Item047> = { id: 47, name: "m047", tags: ["a", "b"] };
