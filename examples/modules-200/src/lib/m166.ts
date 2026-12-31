import { score165, type Item165 } from "./m165";

/** The records of module 166. */
export interface Item166 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind166 = "small" | "medium" | "large";

enum Level166 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score166(item: Item166): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score165({ id: item.id, name: item.name, tags } as Item165);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf166(value: number): Kind166 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store166<T extends Item166 = Item166> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level166 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score166(item), level: Level166.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 166: no item ${id}`;
    }
    return `${item.name} (${kindOf166(score166(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults166: Readonly<Item166> = { id: 166, name: "m166", tags: ["a", "b"] };
