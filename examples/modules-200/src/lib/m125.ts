import { score124, type Item124 } from "./m124";

/** The records of module 125. */
export interface Item125 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind125 = "small" | "medium" | "large";

enum Level125 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score125(item: Item125): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score124({ id: item.id, name: item.name, tags } as Item124);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf125(value: number): Kind125 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store125<T extends Item125 = Item125> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level125 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score125(item), level: Level125.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 125: no item ${id}`;
    }
    return `${item.name} (${kindOf125(score125(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults125: Readonly<Item125> = { id: 125, name: "m125", tags: ["a", "b"] };
