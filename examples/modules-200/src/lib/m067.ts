import { score006, type Item006 } from "./m006";
import { score066, type Item066 } from "./m066";

/** The records of module 67. */
export interface Item067 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind067 = "small" | "medium" | "large";

enum Level067 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score067(item: Item067): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score006({ id: item.id, name: item.name, tags } as Item006);
  total += score066({ id: item.id, name: item.name, tags } as Item066);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf067(value: number): Kind067 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store067<T extends Item067 = Item067> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level067 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score067(item), level: Level067.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 67: no item ${id}`;
    }
    return `${item.name} (${kindOf067(score067(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults067: Readonly<Item067> = { id: 67, name: "m067", tags: ["a", "b"] };
