import { score019, type Item019 } from "./m019";
import { score111, type Item111 } from "./m111";

/** The records of module 112. */
export interface Item112 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind112 = "small" | "medium" | "large";

enum Level112 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score112(item: Item112): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score019({ id: item.id, name: item.name, tags } as Item019);
  total += score111({ id: item.id, name: item.name, tags } as Item111);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf112(value: number): Kind112 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store112<T extends Item112 = Item112> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level112 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score112(item), level: Level112.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 112: no item ${id}`;
    }
    return `${item.name} (${kindOf112(score112(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults112: Readonly<Item112> = { id: 112, name: "m112", tags: ["a", "b"] };
