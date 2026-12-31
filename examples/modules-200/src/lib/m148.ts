import { score084, type Item084 } from "./m084";
import { score139, type Item139 } from "./m139";
import { score147, type Item147, Store147, defaults147 } from "./m147";

/** The records of module 148. */
export interface Item148 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind148 = "small" | "medium" | "large";

enum Level148 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score148(item: Item148): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score084({ id: item.id, name: item.name, tags } as Item084);
  total += score139({ id: item.id, name: item.name, tags } as Item139);
  total += score147({ id: item.id, name: item.name, tags } as Item147);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf148(value: number): Kind148 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store148<T extends Item148 = Item148> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level148 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score148(item), level: Level148.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 148: no item ${id}; ${new Store147().describe(defaults147.id)}`;
    }
    return `${item.name} (${kindOf148(score148(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults148: Readonly<Item148> = { id: 148, name: "m148", tags: ["a", "b"] };
