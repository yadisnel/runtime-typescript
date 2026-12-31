import { score059, type Item059 } from "./m059";
import { score075, type Item075 } from "./m075";
import { score123, type Item123, Store123, defaults123 } from "./m123";

/** The records of module 124. */
export interface Item124 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind124 = "small" | "medium" | "large";

enum Level124 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score124(item: Item124): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score059({ id: item.id, name: item.name, tags } as Item059);
  total += score075({ id: item.id, name: item.name, tags } as Item075);
  total += score123({ id: item.id, name: item.name, tags } as Item123);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf124(value: number): Kind124 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store124<T extends Item124 = Item124> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level124 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score124(item), level: Level124.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 124: no item ${id}; ${new Store123().describe(defaults123.id)}`;
    }
    return `${item.name} (${kindOf124(score124(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults124: Readonly<Item124> = { id: 124, name: "m124", tags: ["a", "b"] };
