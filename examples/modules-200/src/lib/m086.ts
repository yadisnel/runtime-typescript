import { score063, type Item063 } from "./m063";
import { score085, type Item085 } from "./m085";

/** The records of module 86. */
export interface Item086 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind086 = "small" | "medium" | "large";

enum Level086 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score086(item: Item086): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score063({ id: item.id, name: item.name, tags } as Item063);
  total += score085({ id: item.id, name: item.name, tags } as Item085);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf086(value: number): Kind086 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store086<T extends Item086 = Item086> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level086 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score086(item), level: Level086.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 86: no item ${id}`;
    }
    return `${item.name} (${kindOf086(score086(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults086: Readonly<Item086> = { id: 86, name: "m086", tags: ["a", "b"] };
