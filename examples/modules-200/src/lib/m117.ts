import { score068, type Item068 } from "./m068";
import { score116, type Item116 } from "./m116";

/** The records of module 117. */
export interface Item117 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind117 = "small" | "medium" | "large";

enum Level117 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score117(item: Item117): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score068({ id: item.id, name: item.name, tags } as Item068);
  total += score116({ id: item.id, name: item.name, tags } as Item116);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf117(value: number): Kind117 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store117<T extends Item117 = Item117> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level117 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score117(item), level: Level117.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 117: no item ${id}`;
    }
    return `${item.name} (${kindOf117(score117(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults117: Readonly<Item117> = { id: 117, name: "m117", tags: ["a", "b"] };
