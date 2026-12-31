import { score017, type Item017 } from "./m017";
import { score130, type Item130 } from "./m130";
import { score158, type Item158, Store158, defaults158 } from "./m158";

/** The records of module 159. */
export interface Item159 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind159 = "small" | "medium" | "large";

enum Level159 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score159(item: Item159): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score017({ id: item.id, name: item.name, tags } as Item017);
  total += score130({ id: item.id, name: item.name, tags } as Item130);
  total += score158({ id: item.id, name: item.name, tags } as Item158);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf159(value: number): Kind159 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store159<T extends Item159 = Item159> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level159 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score159(item), level: Level159.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 159: no item ${id}; ${new Store158().describe(defaults158.id)}`;
    }
    return `${item.name} (${kindOf159(score159(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults159: Readonly<Item159> = { id: 159, name: "m159", tags: ["a", "b"] };
