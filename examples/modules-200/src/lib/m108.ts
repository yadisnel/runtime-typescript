import { score002, type Item002 } from "./m002";
import { score019, type Item019 } from "./m019";
import { score107, type Item107, Store107, defaults107 } from "./m107";

/** The records of module 108. */
export interface Item108 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind108 = "small" | "medium" | "large";

enum Level108 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score108(item: Item108): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score002({ id: item.id, name: item.name, tags } as Item002);
  total += score019({ id: item.id, name: item.name, tags } as Item019);
  total += score107({ id: item.id, name: item.name, tags } as Item107);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf108(value: number): Kind108 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store108<T extends Item108 = Item108> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level108 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score108(item), level: Level108.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 108: no item ${id}; ${new Store107().describe(defaults107.id)}`;
    }
    return `${item.name} (${kindOf108(score108(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults108: Readonly<Item108> = { id: 108, name: "m108", tags: ["a", "b"] };
