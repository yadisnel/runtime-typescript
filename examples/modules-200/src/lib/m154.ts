import { score111, type Item111 } from "./m111";
import { score126, type Item126 } from "./m126";
import { score153, type Item153 } from "./m153";

/** The records of module 154. */
export interface Item154 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind154 = "small" | "medium" | "large";

enum Level154 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score154(item: Item154): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score111({ id: item.id, name: item.name, tags } as Item111);
  total += score126({ id: item.id, name: item.name, tags } as Item126);
  total += score153({ id: item.id, name: item.name, tags } as Item153);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf154(value: number): Kind154 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store154<T extends Item154 = Item154> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level154 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score154(item), level: Level154.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 154: no item ${id}`;
    }
    return `${item.name} (${kindOf154(score154(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults154: Readonly<Item154> = { id: 154, name: "m154", tags: ["a", "b"] };
