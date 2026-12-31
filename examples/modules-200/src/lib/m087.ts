import { score086, type Item086, Store086, defaults086 } from "./m086";

/** The records of module 87. */
export interface Item087 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind087 = "small" | "medium" | "large";

enum Level087 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score087(item: Item087): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score086({ id: item.id, name: item.name, tags } as Item086);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf087(value: number): Kind087 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store087<T extends Item087 = Item087> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level087 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score087(item), level: Level087.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 87: no item ${id}; ${new Store086().describe(defaults086.id)}`;
    }
    return `${item.name} (${kindOf087(score087(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults087: Readonly<Item087> = { id: 87, name: "m087", tags: ["a", "b"] };
