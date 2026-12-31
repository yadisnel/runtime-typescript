import { score051, type Item051 } from "./m051";

/** The records of module 52. */
export interface Item052 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind052 = "small" | "medium" | "large";

enum Level052 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score052(item: Item052): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score051({ id: item.id, name: item.name, tags } as Item051);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf052(value: number): Kind052 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store052<T extends Item052 = Item052> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level052 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score052(item), level: Level052.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 52: no item ${id}`;
    }
    return `${item.name} (${kindOf052(score052(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults052: Readonly<Item052> = { id: 52, name: "m052", tags: ["a", "b"] };
