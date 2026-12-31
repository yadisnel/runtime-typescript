import { score004, type Item004 } from "./m004";
import { score023, type Item023 } from "./m023";
import { score037, type Item037 } from "./m037";

/** The records of module 38. */
export interface Item038 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind038 = "small" | "medium" | "large";

enum Level038 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score038(item: Item038): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score004({ id: item.id, name: item.name, tags } as Item004);
  total += score023({ id: item.id, name: item.name, tags } as Item023);
  total += score037({ id: item.id, name: item.name, tags } as Item037);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf038(value: number): Kind038 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store038<T extends Item038 = Item038> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level038 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score038(item), level: Level038.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 38: no item ${id}`;
    }
    return `${item.name} (${kindOf038(score038(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults038: Readonly<Item038> = { id: 38, name: "m038", tags: ["a", "b"] };
