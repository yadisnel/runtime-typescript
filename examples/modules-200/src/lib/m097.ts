import { score002, type Item002 } from "./m002";
import { score005, type Item005 } from "./m005";
import { score096, type Item096, Store096, defaults096 } from "./m096";

/** The records of module 97. */
export interface Item097 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind097 = "small" | "medium" | "large";

enum Level097 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score097(item: Item097): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score002({ id: item.id, name: item.name, tags } as Item002);
  total += score005({ id: item.id, name: item.name, tags } as Item005);
  total += score096({ id: item.id, name: item.name, tags } as Item096);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf097(value: number): Kind097 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store097<T extends Item097 = Item097> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level097 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score097(item), level: Level097.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 97: no item ${id}; ${new Store096().describe(defaults096.id)}`;
    }
    return `${item.name} (${kindOf097(score097(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults097: Readonly<Item097> = { id: 97, name: "m097", tags: ["a", "b"] };
