import { score018, type Item018, Store018, defaults018 } from "./m018";

/** The records of module 19. */
export interface Item019 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind019 = "small" | "medium" | "large";

enum Level019 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score019(item: Item019): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score018({ id: item.id, name: item.name, tags } as Item018);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf019(value: number): Kind019 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store019<T extends Item019 = Item019> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level019 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score019(item), level: Level019.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 19: no item ${id}; ${new Store018().describe(defaults018.id)}`;
    }
    return `${item.name} (${kindOf019(score019(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults019: Readonly<Item019> = { id: 19, name: "m019", tags: ["a", "b"] };
