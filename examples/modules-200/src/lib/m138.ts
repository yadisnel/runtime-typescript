import { score023, type Item023 } from "./m023";
import { score090, type Item090 } from "./m090";
import { score137, type Item137 } from "./m137";

/** The records of module 138. */
export interface Item138 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind138 = "small" | "medium" | "large";

enum Level138 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score138(item: Item138): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score023({ id: item.id, name: item.name, tags } as Item023);
  total += score090({ id: item.id, name: item.name, tags } as Item090);
  total += score137({ id: item.id, name: item.name, tags } as Item137);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf138(value: number): Kind138 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store138<T extends Item138 = Item138> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level138 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score138(item), level: Level138.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 138: no item ${id}`;
    }
    return `${item.name} (${kindOf138(score138(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults138: Readonly<Item138> = { id: 138, name: "m138", tags: ["a", "b"] };
