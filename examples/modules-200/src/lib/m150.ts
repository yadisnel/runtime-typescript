import { score149, type Item149, Store149, defaults149 } from "./m149";

/** The records of module 150. */
export interface Item150 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind150 = "small" | "medium" | "large";

enum Level150 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score150(item: Item150): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score149({ id: item.id, name: item.name, tags } as Item149);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf150(value: number): Kind150 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store150<T extends Item150 = Item150> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level150 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score150(item), level: Level150.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 150: no item ${id}; ${new Store149().describe(defaults149.id)}`;
    }
    return `${item.name} (${kindOf150(score150(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults150: Readonly<Item150> = { id: 150, name: "m150", tags: ["a", "b"] };
