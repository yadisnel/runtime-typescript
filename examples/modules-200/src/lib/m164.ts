import { score163, type Item163 } from "./m163";

/** The records of module 164. */
export interface Item164 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind164 = "small" | "medium" | "large";

enum Level164 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score164(item: Item164): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score163({ id: item.id, name: item.name, tags } as Item163);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf164(value: number): Kind164 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store164<T extends Item164 = Item164> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level164 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score164(item), level: Level164.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 164: no item ${id}`;
    }
    return `${item.name} (${kindOf164(score164(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults164: Readonly<Item164> = { id: 164, name: "m164", tags: ["a", "b"] };
