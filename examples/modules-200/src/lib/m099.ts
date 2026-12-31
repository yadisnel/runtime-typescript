import { score067, type Item067 } from "./m067";
import { score098, type Item098, Store098, defaults098 } from "./m098";

/** The records of module 99. */
export interface Item099 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind099 = "small" | "medium" | "large";

enum Level099 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score099(item: Item099): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score067({ id: item.id, name: item.name, tags } as Item067);
  total += score098({ id: item.id, name: item.name, tags } as Item098);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf099(value: number): Kind099 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store099<T extends Item099 = Item099> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level099 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score099(item), level: Level099.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 99: no item ${id}; ${new Store098().describe(defaults098.id)}`;
    }
    return `${item.name} (${kindOf099(score099(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults099: Readonly<Item099> = { id: 99, name: "m099", tags: ["a", "b"] };
