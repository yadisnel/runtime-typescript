import { score048, type Item048, Store048, defaults048 } from "./m048";

/** The records of module 49. */
export interface Item049 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind049 = "small" | "medium" | "large";

enum Level049 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score049(item: Item049): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score048({ id: item.id, name: item.name, tags } as Item048);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf049(value: number): Kind049 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store049<T extends Item049 = Item049> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level049 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score049(item), level: Level049.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 49: no item ${id}; ${new Store048().describe(defaults048.id)}`;
    }
    return `${item.name} (${kindOf049(score049(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults049: Readonly<Item049> = { id: 49, name: "m049", tags: ["a", "b"] };
