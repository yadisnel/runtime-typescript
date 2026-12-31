import { score006, type Item006 } from "./m006";
import { score173, type Item173, Store173, defaults173 } from "./m173";

/** The records of module 174. */
interface Item174 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind174 = "small" | "medium" | "large";

enum Level174 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score174(item: Item174): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score006({ id: item.id, name: item.name, tags } as Item006);
  total += score173({ id: item.id, name: item.name, tags } as Item173);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf174(value: number): Kind174 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store174<T extends Item174 = Item174> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level174 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score174(item), level: Level174.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 174: no item ${id}; ${new Store173().describe(defaults173.id)}`;
    }
    return `${item.name} (${kindOf174(score174(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults174: Readonly<Item174> = { id: 174, name: "m174", tags: ["a", "b"] };
