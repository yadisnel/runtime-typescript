import { score053, type Item053 } from "./m053";

/** The records of module 54. */
export interface Item054 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind054 = "small" | "medium" | "large";

enum Level054 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score054(item: Item054): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score053({ id: item.id, name: item.name, tags } as Item053);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf054(value: number): Kind054 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store054<T extends Item054 = Item054> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level054 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score054(item), level: Level054.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 54: no item ${id}`;
    }
    return `${item.name} (${kindOf054(score054(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults054: Readonly<Item054> = { id: 54, name: "m054", tags: ["a", "b"] };
