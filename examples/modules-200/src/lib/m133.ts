import { score132, type Item132 } from "./m132";

/** The records of module 133. */
export interface Item133 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind133 = "small" | "medium" | "large";

enum Level133 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score133(item: Item133): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score132({ id: item.id, name: item.name, tags } as Item132);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf133(value: number): Kind133 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store133<T extends Item133 = Item133> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level133 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score133(item), level: Level133.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 133: no item ${id}`;
    }
    return `${item.name} (${kindOf133(score133(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults133: Readonly<Item133> = { id: 133, name: "m133", tags: ["a", "b"] };
