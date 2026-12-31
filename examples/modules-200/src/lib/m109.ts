import { score045, type Item045 } from "./m045";
import { score062, type Item062 } from "./m062";
import { score108, type Item108, Store108, defaults108 } from "./m108";

/** The records of module 109. */
export interface Item109 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind109 = "small" | "medium" | "large";

enum Level109 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score109(item: Item109): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score045({ id: item.id, name: item.name, tags } as Item045);
  total += score062({ id: item.id, name: item.name, tags } as Item062);
  total += score108({ id: item.id, name: item.name, tags } as Item108);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf109(value: number): Kind109 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store109<T extends Item109 = Item109> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level109 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score109(item), level: Level109.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 109: no item ${id}; ${new Store108().describe(defaults108.id)}`;
    }
    return `${item.name} (${kindOf109(score109(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults109: Readonly<Item109> = { id: 109, name: "m109", tags: ["a", "b"] };
