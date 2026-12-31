import { score071, type Item071 } from "./m071";
import { score127, type Item127 } from "./m127";
import { score140, type Item140 } from "./m140";

/** The records of module 141. */
export interface Item141 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind141 = "small" | "medium" | "large";

enum Level141 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score141(item: Item141): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score071({ id: item.id, name: item.name, tags } as Item071);
  total += score127({ id: item.id, name: item.name, tags } as Item127);
  total += score140({ id: item.id, name: item.name, tags } as Item140);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf141(value: number): Kind141 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store141<T extends Item141 = Item141> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level141 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score141(item), level: Level141.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 141: no item ${id}`;
    }
    return `${item.name} (${kindOf141(score141(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults141: Readonly<Item141> = { id: 141, name: "m141", tags: ["a", "b"] };
