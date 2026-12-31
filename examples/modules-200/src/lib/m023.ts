import { score015, type Item015 } from "./m015";
import { score022, type Item022 } from "./m022";

/** The records of module 23. */
export interface Item023 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind023 = "small" | "medium" | "large";

enum Level023 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score023(item: Item023): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score015({ id: item.id, name: item.name, tags } as Item015);
  total += score022({ id: item.id, name: item.name, tags } as Item022);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf023(value: number): Kind023 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store023<T extends Item023 = Item023> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level023 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score023(item), level: Level023.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 23: no item ${id}`;
    }
    return `${item.name} (${kindOf023(score023(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults023: Readonly<Item023> = { id: 23, name: "m023", tags: ["a", "b"] };
