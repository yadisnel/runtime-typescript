import { score091, type Item091 } from "./m091";
import { score103, type Item103, Store103, defaults103 } from "./m103";

/** The records of module 104. */
export interface Item104 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind104 = "small" | "medium" | "large";

enum Level104 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score104(item: Item104): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score091({ id: item.id, name: item.name, tags } as Item091);
  total += score103({ id: item.id, name: item.name, tags } as Item103);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf104(value: number): Kind104 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store104<T extends Item104 = Item104> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level104 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score104(item), level: Level104.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 104: no item ${id}; ${new Store103().describe(defaults103.id)}`;
    }
    return `${item.name} (${kindOf104(score104(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults104: Readonly<Item104> = { id: 104, name: "m104", tags: ["a", "b"] };
