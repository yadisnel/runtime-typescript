import { score012, type Item012 } from "./m012";
import { score084, type Item084 } from "./m084";

/** The records of module 85. */
export interface Item085 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind085 = "small" | "medium" | "large";

enum Level085 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score085(item: Item085): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score012({ id: item.id, name: item.name, tags } as Item012);
  total += score084({ id: item.id, name: item.name, tags } as Item084);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf085(value: number): Kind085 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store085<T extends Item085 = Item085> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level085 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score085(item), level: Level085.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 85: no item ${id}`;
    }
    return `${item.name} (${kindOf085(score085(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults085: Readonly<Item085> = { id: 85, name: "m085", tags: ["a", "b"] };
