import { score010, type Item010 } from "./m010";
import { score090, type Item090, Store090, defaults090 } from "./m090";

/** The records of module 91. */
export interface Item091 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind091 = "small" | "medium" | "large";

enum Level091 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score091(item: Item091): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score010({ id: item.id, name: item.name, tags } as Item010);
  total += score090({ id: item.id, name: item.name, tags } as Item090);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf091(value: number): Kind091 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store091<T extends Item091 = Item091> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level091 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score091(item), level: Level091.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 91: no item ${id}; ${new Store090().describe(defaults090.id)}`;
    }
    return `${item.name} (${kindOf091(score091(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults091: Readonly<Item091> = { id: 91, name: "m091", tags: ["a", "b"] };
