import { score062, type Item062 } from "./m062";
import { score125, type Item125, Store125, defaults125 } from "./m125";

/** The records of module 126. */
export interface Item126 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind126 = "small" | "medium" | "large";

enum Level126 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score126(item: Item126): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score062({ id: item.id, name: item.name, tags } as Item062);
  total += score125({ id: item.id, name: item.name, tags } as Item125);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf126(value: number): Kind126 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store126<T extends Item126 = Item126> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level126 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score126(item), level: Level126.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 126: no item ${id}; ${new Store125().describe(defaults125.id)}`;
    }
    return `${item.name} (${kindOf126(score126(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults126: Readonly<Item126> = { id: 126, name: "m126", tags: ["a", "b"] };
