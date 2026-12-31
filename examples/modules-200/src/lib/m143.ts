import { score003, type Item003 } from "./m003";
import { score095, type Item095 } from "./m095";
import { score142, type Item142, Store142, defaults142 } from "./m142";

/** The records of module 143. */
export interface Item143 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind143 = "small" | "medium" | "large";

enum Level143 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score143(item: Item143): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score003({ id: item.id, name: item.name, tags } as Item003);
  total += score095({ id: item.id, name: item.name, tags } as Item095);
  total += score142({ id: item.id, name: item.name, tags } as Item142);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf143(value: number): Kind143 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store143<T extends Item143 = Item143> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level143 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score143(item), level: Level143.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 143: no item ${id}; ${new Store142().describe(defaults142.id)}`;
    }
    return `${item.name} (${kindOf143(score143(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults143: Readonly<Item143> = { id: 143, name: "m143", tags: ["a", "b"] };
