import { score076, type Item076, Store076, defaults076 } from "./m076";

/** The records of module 77. */
export interface Item077 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind077 = "small" | "medium" | "large";

enum Level077 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score077(item: Item077): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score076({ id: item.id, name: item.name, tags } as Item076);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf077(value: number): Kind077 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store077<T extends Item077 = Item077> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level077 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score077(item), level: Level077.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 77: no item ${id}; ${new Store076().describe(defaults076.id)}`;
    }
    return `${item.name} (${kindOf077(score077(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults077: Readonly<Item077> = { id: 77, name: "m077", tags: ["a", "b"] };
