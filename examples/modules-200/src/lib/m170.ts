import { score024, type Item024 } from "./m024";
import { score057, type Item057 } from "./m057";
import { score169, type Item169, Store169, defaults169 } from "./m169";

/** The records of module 170. */
export interface Item170 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind170 = "small" | "medium" | "large";

enum Level170 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score170(item: Item170): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score024({ id: item.id, name: item.name, tags } as Item024);
  total += score057({ id: item.id, name: item.name, tags } as Item057);
  total += score169({ id: item.id, name: item.name, tags } as Item169);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf170(value: number): Kind170 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store170<T extends Item170 = Item170> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level170 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score170(item), level: Level170.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 170: no item ${id}; ${new Store169().describe(defaults169.id)}`;
    }
    return `${item.name} (${kindOf170(score170(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults170: Readonly<Item170> = { id: 170, name: "m170", tags: ["a", "b"] };
