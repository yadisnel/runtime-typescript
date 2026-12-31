import { score013, type Item013 } from "./m013";
import { score019, type Item019 } from "./m019";
import { score042, type Item042 } from "./m042";

/** The records of module 43. */
export interface Item043 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind043 = "small" | "medium" | "large";

enum Level043 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score043(item: Item043): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score013({ id: item.id, name: item.name, tags } as Item013);
  total += score019({ id: item.id, name: item.name, tags } as Item019);
  total += score042({ id: item.id, name: item.name, tags } as Item042);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf043(value: number): Kind043 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store043<T extends Item043 = Item043> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level043 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score043(item), level: Level043.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 43: no item ${id}`;
    }
    return `${item.name} (${kindOf043(score043(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults043: Readonly<Item043> = { id: 43, name: "m043", tags: ["a", "b"] };
