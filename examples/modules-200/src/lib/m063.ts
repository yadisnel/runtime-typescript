import { score018, type Item018 } from "./m018";
import { score046, type Item046 } from "./m046";
import { score062, type Item062, Store062, defaults062 } from "./m062";

/** The records of module 63. */
export interface Item063 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind063 = "small" | "medium" | "large";

enum Level063 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score063(item: Item063): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score018({ id: item.id, name: item.name, tags } as Item018);
  total += score046({ id: item.id, name: item.name, tags } as Item046);
  total += score062({ id: item.id, name: item.name, tags } as Item062);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf063(value: number): Kind063 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store063<T extends Item063 = Item063> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level063 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score063(item), level: Level063.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 63: no item ${id}; ${new Store062().describe(defaults062.id)}`;
    }
    return `${item.name} (${kindOf063(score063(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults063: Readonly<Item063> = { id: 63, name: "m063", tags: ["a", "b"] };
