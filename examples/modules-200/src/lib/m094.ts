import { score044, type Item044 } from "./m044";
import { score090, type Item090 } from "./m090";
import { score093, type Item093 } from "./m093";

/** The records of module 94. */
export interface Item094 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind094 = "small" | "medium" | "large";

enum Level094 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score094(item: Item094): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score044({ id: item.id, name: item.name, tags } as Item044);
  total += score090({ id: item.id, name: item.name, tags } as Item090);
  total += score093({ id: item.id, name: item.name, tags } as Item093);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf094(value: number): Kind094 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store094<T extends Item094 = Item094> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level094 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score094(item), level: Level094.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 94: no item ${id}`;
    }
    return `${item.name} (${kindOf094(score094(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults094: Readonly<Item094> = { id: 94, name: "m094", tags: ["a", "b"] };
