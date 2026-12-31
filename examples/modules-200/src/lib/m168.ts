import { score041, type Item041 } from "./m041";
import { score167, type Item167 } from "./m167";

/** The records of module 168. */
export interface Item168 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind168 = "small" | "medium" | "large";

enum Level168 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score168(item: Item168): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score041({ id: item.id, name: item.name, tags } as Item041);
  total += score167({ id: item.id, name: item.name, tags } as Item167);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf168(value: number): Kind168 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store168<T extends Item168 = Item168> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level168 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score168(item), level: Level168.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 168: no item ${id}`;
    }
    return `${item.name} (${kindOf168(score168(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults168: Readonly<Item168> = { id: 168, name: "m168", tags: ["a", "b"] };
