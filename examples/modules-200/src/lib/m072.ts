import { score071, type Item071, Store071, defaults071 } from "./m071";

/** The records of module 72. */
export interface Item072 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind072 = "small" | "medium" | "large";

enum Level072 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score072(item: Item072): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score071({ id: item.id, name: item.name, tags } as Item071);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf072(value: number): Kind072 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store072<T extends Item072 = Item072> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level072 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score072(item), level: Level072.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 72: no item ${id}; ${new Store071().describe(defaults071.id)}`;
    }
    return `${item.name} (${kindOf072(score072(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults072: Readonly<Item072> = { id: 72, name: "m072", tags: ["a", "b"] };
