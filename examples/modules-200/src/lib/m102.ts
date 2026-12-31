import { score101, type Item101 } from "./m101";

/** The records of module 102. */
export interface Item102 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind102 = "small" | "medium" | "large";

enum Level102 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score102(item: Item102): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score101({ id: item.id, name: item.name, tags } as Item101);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf102(value: number): Kind102 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store102<T extends Item102 = Item102> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level102 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score102(item), level: Level102.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 102: no item ${id}`;
    }
    return `${item.name} (${kindOf102(score102(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults102: Readonly<Item102> = { id: 102, name: "m102", tags: ["a", "b"] };
