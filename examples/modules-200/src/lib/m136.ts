import { score135, type Item135, Store135, defaults135 } from "./m135";

/** The records of module 136. */
export interface Item136 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind136 = "small" | "medium" | "large";

enum Level136 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score136(item: Item136): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score135({ id: item.id, name: item.name, tags } as Item135);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf136(value: number): Kind136 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store136<T extends Item136 = Item136> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level136 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score136(item), level: Level136.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 136: no item ${id}; ${new Store135().describe(defaults135.id)}`;
    }
    return `${item.name} (${kindOf136(score136(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults136: Readonly<Item136> = { id: 136, name: "m136", tags: ["a", "b"] };
