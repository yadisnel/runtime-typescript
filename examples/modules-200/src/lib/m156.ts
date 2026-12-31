import { score090, type Item090 } from "./m090";
import { score139, type Item139 } from "./m139";
import { score155, type Item155 } from "./m155";

/** The records of module 156. */
export interface Item156 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind156 = "small" | "medium" | "large";

enum Level156 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score156(item: Item156): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score090({ id: item.id, name: item.name, tags } as Item090);
  total += score139({ id: item.id, name: item.name, tags } as Item139);
  total += score155({ id: item.id, name: item.name, tags } as Item155);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf156(value: number): Kind156 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store156<T extends Item156 = Item156> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level156 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score156(item), level: Level156.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 156: no item ${id}`;
    }
    return `${item.name} (${kindOf156(score156(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults156: Readonly<Item156> = { id: 156, name: "m156", tags: ["a", "b"] };
