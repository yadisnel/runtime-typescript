import { score016, type Item016 } from "./m016";
import { score020, type Item020 } from "./m020";
import { score036, type Item036 } from "./m036";

/** The records of module 37. */
export interface Item037 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind037 = "small" | "medium" | "large";

enum Level037 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score037(item: Item037): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score016({ id: item.id, name: item.name, tags } as Item016);
  total += score020({ id: item.id, name: item.name, tags } as Item020);
  total += score036({ id: item.id, name: item.name, tags } as Item036);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf037(value: number): Kind037 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store037<T extends Item037 = Item037> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level037 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score037(item), level: Level037.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 37: no item ${id}`;
    }
    return `${item.name} (${kindOf037(score037(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults037: Readonly<Item037> = { id: 37, name: "m037", tags: ["a", "b"] };
