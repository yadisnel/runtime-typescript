import { score051, type Item051 } from "./m051";
import { score082, type Item082 } from "./m082";
import { score150, type Item150, Store150, defaults150 } from "./m150";

/** The records of module 151. */
export interface Item151 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind151 = "small" | "medium" | "large";

enum Level151 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score151(item: Item151): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score051({ id: item.id, name: item.name, tags } as Item051);
  total += score082({ id: item.id, name: item.name, tags } as Item082);
  total += score150({ id: item.id, name: item.name, tags } as Item150);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf151(value: number): Kind151 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store151<T extends Item151 = Item151> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level151 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score151(item), level: Level151.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 151: no item ${id}; ${new Store150().describe(defaults150.id)}`;
    }
    return `${item.name} (${kindOf151(score151(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults151: Readonly<Item151> = { id: 151, name: "m151", tags: ["a", "b"] };
