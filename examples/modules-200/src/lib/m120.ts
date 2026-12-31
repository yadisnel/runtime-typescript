import { score050, type Item050 } from "./m050";
import { score091, type Item091 } from "./m091";
import { score119, type Item119, Store119, defaults119 } from "./m119";

/** The records of module 120. */
export interface Item120 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind120 = "small" | "medium" | "large";

enum Level120 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score120(item: Item120): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score050({ id: item.id, name: item.name, tags } as Item050);
  total += score091({ id: item.id, name: item.name, tags } as Item091);
  total += score119({ id: item.id, name: item.name, tags } as Item119);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf120(value: number): Kind120 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store120<T extends Item120 = Item120> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level120 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score120(item), level: Level120.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 120: no item ${id}; ${new Store119().describe(defaults119.id)}`;
    }
    return `${item.name} (${kindOf120(score120(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults120: Readonly<Item120> = { id: 120, name: "m120", tags: ["a", "b"] };
