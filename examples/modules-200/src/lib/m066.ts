import { score065, type Item065, Store065, defaults065 } from "./m065";

/** The records of module 66. */
export interface Item066 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind066 = "small" | "medium" | "large";

enum Level066 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score066(item: Item066): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score065({ id: item.id, name: item.name, tags } as Item065);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf066(value: number): Kind066 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store066<T extends Item066 = Item066> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level066 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score066(item), level: Level066.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 66: no item ${id}; ${new Store065().describe(defaults065.id)}`;
    }
    return `${item.name} (${kindOf066(score066(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults066: Readonly<Item066> = { id: 66, name: "m066", tags: ["a", "b"] };
