import { score017, type Item017 } from "./m017";
import { score050, type Item050 } from "./m050";

/** The records of module 51. */
export interface Item051 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind051 = "small" | "medium" | "large";

enum Level051 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score051(item: Item051): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score017({ id: item.id, name: item.name, tags } as Item017);
  total += score050({ id: item.id, name: item.name, tags } as Item050);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf051(value: number): Kind051 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store051<T extends Item051 = Item051> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level051 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score051(item), level: Level051.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 51: no item ${id}`;
    }
    return `${item.name} (${kindOf051(score051(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults051: Readonly<Item051> = { id: 51, name: "m051", tags: ["a", "b"] };
