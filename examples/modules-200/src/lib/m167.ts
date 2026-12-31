import { score008, type Item008 } from "./m008";
import { score166, type Item166 } from "./m166";

/** The records of module 167. */
export interface Item167 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind167 = "small" | "medium" | "large";

enum Level167 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score167(item: Item167): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score008({ id: item.id, name: item.name, tags } as Item008);
  total += score166({ id: item.id, name: item.name, tags } as Item166);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf167(value: number): Kind167 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store167<T extends Item167 = Item167> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level167 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score167(item), level: Level167.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 167: no item ${id}`;
    }
    return `${item.name} (${kindOf167(score167(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults167: Readonly<Item167> = { id: 167, name: "m167", tags: ["a", "b"] };
