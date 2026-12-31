import { score009, type Item009 } from "./m009";
import { score015, type Item015 } from "./m015";
import { score016, type Item016, Store016, defaults016 } from "./m016";

/** The records of module 17. */
export interface Item017 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind017 = "small" | "medium" | "large";

enum Level017 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score017(item: Item017): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score009({ id: item.id, name: item.name, tags } as Item009);
  total += score015({ id: item.id, name: item.name, tags } as Item015);
  total += score016({ id: item.id, name: item.name, tags } as Item016);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf017(value: number): Kind017 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store017<T extends Item017 = Item017> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level017 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score017(item), level: Level017.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 17: no item ${id}; ${new Store016().describe(defaults016.id)}`;
    }
    return `${item.name} (${kindOf017(score017(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults017: Readonly<Item017> = { id: 17, name: "m017", tags: ["a", "b"] };
