import { score087, type Item087, Store087, defaults087 } from "./m087";

/** The records of module 88. */
export interface Item088 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind088 = "small" | "medium" | "large";

enum Level088 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score088(item: Item088): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score087({ id: item.id, name: item.name, tags } as Item087);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf088(value: number): Kind088 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store088<T extends Item088 = Item088> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level088 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score088(item), level: Level088.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 88: no item ${id}; ${new Store087().describe(defaults087.id)}`;
    }
    return `${item.name} (${kindOf088(score088(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults088: Readonly<Item088> = { id: 88, name: "m088", tags: ["a", "b"] };
