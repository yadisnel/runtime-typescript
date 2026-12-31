import { score034, type Item034 } from "./m034";
import { score138, type Item138 } from "./m138";

/** The records of module 139. */
export interface Item139 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind139 = "small" | "medium" | "large";

enum Level139 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score139(item: Item139): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score034({ id: item.id, name: item.name, tags } as Item034);
  total += score138({ id: item.id, name: item.name, tags } as Item138);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf139(value: number): Kind139 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store139<T extends Item139 = Item139> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level139 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score139(item), level: Level139.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 139: no item ${id}`;
    }
    return `${item.name} (${kindOf139(score139(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults139: Readonly<Item139> = { id: 139, name: "m139", tags: ["a", "b"] };
