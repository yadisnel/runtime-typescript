import { score117, type Item117 } from "./m117";

/** The records of module 118. */
export interface Item118 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind118 = "small" | "medium" | "large";

enum Level118 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score118(item: Item118): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score117({ id: item.id, name: item.name, tags } as Item117);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf118(value: number): Kind118 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store118<T extends Item118 = Item118> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level118 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score118(item), level: Level118.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 118: no item ${id}`;
    }
    return `${item.name} (${kindOf118(score118(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults118: Readonly<Item118> = { id: 118, name: "m118", tags: ["a", "b"] };
