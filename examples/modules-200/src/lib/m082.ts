import { score013, type Item013 } from "./m013";
import { score080, type Item080 } from "./m080";
import { score081, type Item081 } from "./m081";

/** The records of module 82. */
export interface Item082 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind082 = "small" | "medium" | "large";

enum Level082 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score082(item: Item082): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score013({ id: item.id, name: item.name, tags } as Item013);
  total += score080({ id: item.id, name: item.name, tags } as Item080);
  total += score081({ id: item.id, name: item.name, tags } as Item081);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf082(value: number): Kind082 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store082<T extends Item082 = Item082> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level082 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score082(item), level: Level082.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 82: no item ${id}`;
    }
    return `${item.name} (${kindOf082(score082(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults082: Readonly<Item082> = { id: 82, name: "m082", tags: ["a", "b"] };
