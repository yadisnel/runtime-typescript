import { score007, type Item007 } from "./m007";
import { score017, type Item017 } from "./m017";
import { score024, type Item024, Store024, defaults024 } from "./m024";

/** The records of module 25. */
export interface Item025 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind025 = "small" | "medium" | "large";

enum Level025 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score025(item: Item025): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score007({ id: item.id, name: item.name, tags } as Item007);
  total += score017({ id: item.id, name: item.name, tags } as Item017);
  total += score024({ id: item.id, name: item.name, tags } as Item024);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf025(value: number): Kind025 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store025<T extends Item025 = Item025> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level025 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score025(item), level: Level025.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 25: no item ${id}; ${new Store024().describe(defaults024.id)}`;
    }
    return `${item.name} (${kindOf025(score025(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults025: Readonly<Item025> = { id: 25, name: "m025", tags: ["a", "b"] };
