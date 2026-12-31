import { score013, type Item013 } from "./m013";
import { score027, type Item027 } from "./m027";
import { score055, type Item055 } from "./m055";

/** The records of module 56. */
export interface Item056 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind056 = "small" | "medium" | "large";

enum Level056 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score056(item: Item056): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score013({ id: item.id, name: item.name, tags } as Item013);
  total += score027({ id: item.id, name: item.name, tags } as Item027);
  total += score055({ id: item.id, name: item.name, tags } as Item055);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf056(value: number): Kind056 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store056<T extends Item056 = Item056> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level056 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score056(item), level: Level056.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 56: no item ${id}`;
    }
    return `${item.name} (${kindOf056(score056(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults056: Readonly<Item056> = { id: 56, name: "m056", tags: ["a", "b"] };
