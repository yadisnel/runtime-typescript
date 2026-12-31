import { score154, type Item154, Store154, defaults154 } from "./m154";

/** The records of module 155. */
export interface Item155 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind155 = "small" | "medium" | "large";

enum Level155 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score155(item: Item155): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score154({ id: item.id, name: item.name, tags } as Item154);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf155(value: number): Kind155 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store155<T extends Item155 = Item155> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level155 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score155(item), level: Level155.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 155: no item ${id}; ${new Store154().describe(defaults154.id)}`;
    }
    return `${item.name} (${kindOf155(score155(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults155: Readonly<Item155> = { id: 155, name: "m155", tags: ["a", "b"] };
