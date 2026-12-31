import { score010, type Item010 } from "./m010";
import { score022, type Item022 } from "./m022";
import { score031, type Item031 } from "./m031";

/** The records of module 32. */
export interface Item032 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind032 = "small" | "medium" | "large";

enum Level032 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score032(item: Item032): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score010({ id: item.id, name: item.name, tags } as Item010);
  total += score022({ id: item.id, name: item.name, tags } as Item022);
  total += score031({ id: item.id, name: item.name, tags } as Item031);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf032(value: number): Kind032 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store032<T extends Item032 = Item032> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level032 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score032(item), level: Level032.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 32: no item ${id}`;
    }
    return `${item.name} (${kindOf032(score032(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults032: Readonly<Item032> = { id: 32, name: "m032", tags: ["a", "b"] };
