import { score022, type Item022 } from "./m022";
import { score031, type Item031 } from "./m031";
import { score089, type Item089, Store089, defaults089 } from "./m089";

/** The records of module 90. */
export interface Item090 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind090 = "small" | "medium" | "large";

enum Level090 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score090(item: Item090): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score022({ id: item.id, name: item.name, tags } as Item022);
  total += score031({ id: item.id, name: item.name, tags } as Item031);
  total += score089({ id: item.id, name: item.name, tags } as Item089);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf090(value: number): Kind090 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store090<T extends Item090 = Item090> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level090 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score090(item), level: Level090.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 90: no item ${id}; ${new Store089().describe(defaults089.id)}`;
    }
    return `${item.name} (${kindOf090(score090(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults090: Readonly<Item090> = { id: 90, name: "m090", tags: ["a", "b"] };
