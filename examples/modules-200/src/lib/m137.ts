import { score070, type Item070 } from "./m070";
import { score136, type Item136 } from "./m136";

/** The records of module 137. */
export interface Item137 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind137 = "small" | "medium" | "large";

enum Level137 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score137(item: Item137): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score070({ id: item.id, name: item.name, tags } as Item070);
  total += score136({ id: item.id, name: item.name, tags } as Item136);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf137(value: number): Kind137 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store137<T extends Item137 = Item137> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level137 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score137(item), level: Level137.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 137: no item ${id}`;
    }
    return `${item.name} (${kindOf137(score137(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults137: Readonly<Item137> = { id: 137, name: "m137", tags: ["a", "b"] };
