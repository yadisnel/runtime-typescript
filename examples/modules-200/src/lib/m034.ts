import { score013, type Item013 } from "./m013";
import { score018, type Item018 } from "./m018";
import { score033, type Item033, Store033, defaults033 } from "./m033";

/** The records of module 34. */
export interface Item034 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind034 = "small" | "medium" | "large";

enum Level034 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score034(item: Item034): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score013({ id: item.id, name: item.name, tags } as Item013);
  total += score018({ id: item.id, name: item.name, tags } as Item018);
  total += score033({ id: item.id, name: item.name, tags } as Item033);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf034(value: number): Kind034 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store034<T extends Item034 = Item034> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level034 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score034(item), level: Level034.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 34: no item ${id}; ${new Store033().describe(defaults033.id)}`;
    }
    return `${item.name} (${kindOf034(score034(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults034: Readonly<Item034> = { id: 34, name: "m034", tags: ["a", "b"] };
