import { score018, type Item018 } from "./m018";
import { score067, type Item067, Store067, defaults067 } from "./m067";

/** The records of module 68. */
export interface Item068 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind068 = "small" | "medium" | "large";

enum Level068 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score068(item: Item068): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score018({ id: item.id, name: item.name, tags } as Item018);
  total += score067({ id: item.id, name: item.name, tags } as Item067);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf068(value: number): Kind068 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store068<T extends Item068 = Item068> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level068 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score068(item), level: Level068.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 68: no item ${id}; ${new Store067().describe(defaults067.id)}`;
    }
    return `${item.name} (${kindOf068(score068(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults068: Readonly<Item068> = { id: 68, name: "m068", tags: ["a", "b"] };
