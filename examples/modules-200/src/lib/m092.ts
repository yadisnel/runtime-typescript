import { score086, type Item086 } from "./m086";
import { score091, type Item091 } from "./m091";

/** The records of module 92. */
export interface Item092 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind092 = "small" | "medium" | "large";

enum Level092 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score092(item: Item092): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score086({ id: item.id, name: item.name, tags } as Item086);
  total += score091({ id: item.id, name: item.name, tags } as Item091);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf092(value: number): Kind092 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store092<T extends Item092 = Item092> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level092 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score092(item), level: Level092.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 92: no item ${id}`;
    }
    return `${item.name} (${kindOf092(score092(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults092: Readonly<Item092> = { id: 92, name: "m092", tags: ["a", "b"] };
