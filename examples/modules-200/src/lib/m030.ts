import { score007, type Item007 } from "./m007";
import { score020, type Item020 } from "./m020";
import { score029, type Item029 } from "./m029";

/** The records of module 30. */
export interface Item030 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind030 = "small" | "medium" | "large";

enum Level030 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score030(item: Item030): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score007({ id: item.id, name: item.name, tags } as Item007);
  total += score020({ id: item.id, name: item.name, tags } as Item020);
  total += score029({ id: item.id, name: item.name, tags } as Item029);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf030(value: number): Kind030 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store030<T extends Item030 = Item030> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level030 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score030(item), level: Level030.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 30: no item ${id}`;
    }
    return `${item.name} (${kindOf030(score030(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults030: Readonly<Item030> = { id: 30, name: "m030", tags: ["a", "b"] };
