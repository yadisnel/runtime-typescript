import { score018, type Item018 } from "./m018";
import { score059, type Item059 } from "./m059";
import { score120, type Item120, Store120, defaults120 } from "./m120";

/** The records of module 121. */
export interface Item121 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind121 = "small" | "medium" | "large";

enum Level121 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score121(item: Item121): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score018({ id: item.id, name: item.name, tags } as Item018);
  total += score059({ id: item.id, name: item.name, tags } as Item059);
  total += score120({ id: item.id, name: item.name, tags } as Item120);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf121(value: number): Kind121 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store121<T extends Item121 = Item121> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level121 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score121(item), level: Level121.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 121: no item ${id}; ${new Store120().describe(defaults120.id)}`;
    }
    return `${item.name} (${kindOf121(score121(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults121: Readonly<Item121> = { id: 121, name: "m121", tags: ["a", "b"] };
