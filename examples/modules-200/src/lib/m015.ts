import { score006, type Item006 } from "./m006";
import { score014, type Item014, Store014, defaults014 } from "./m014";

/** The records of module 15. */
export interface Item015 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind015 = "small" | "medium" | "large";

enum Level015 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score015(item: Item015): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score006({ id: item.id, name: item.name, tags } as Item006);
  total += score014({ id: item.id, name: item.name, tags } as Item014);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf015(value: number): Kind015 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store015<T extends Item015 = Item015> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level015 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score015(item), level: Level015.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 15: no item ${id}; ${new Store014().describe(defaults014.id)}`;
    }
    return `${item.name} (${kindOf015(score015(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults015: Readonly<Item015> = { id: 15, name: "m015", tags: ["a", "b"] };
