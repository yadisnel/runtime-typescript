import { score113, type Item113, Store113, defaults113 } from "./m113";

/** The records of module 114. */
export interface Item114 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind114 = "small" | "medium" | "large";

enum Level114 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score114(item: Item114): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score113({ id: item.id, name: item.name, tags } as Item113);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf114(value: number): Kind114 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store114<T extends Item114 = Item114> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level114 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score114(item), level: Level114.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 114: no item ${id}; ${new Store113().describe(defaults113.id)}`;
    }
    return `${item.name} (${kindOf114(score114(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults114: Readonly<Item114> = { id: 114, name: "m114", tags: ["a", "b"] };
