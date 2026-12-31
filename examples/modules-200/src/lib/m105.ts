import { score006, type Item006 } from "./m006";
import { score020, type Item020 } from "./m020";
import { score104, type Item104, Store104, defaults104 } from "./m104";

/** The records of module 105. */
export interface Item105 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind105 = "small" | "medium" | "large";

enum Level105 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score105(item: Item105): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score006({ id: item.id, name: item.name, tags } as Item006);
  total += score020({ id: item.id, name: item.name, tags } as Item020);
  total += score104({ id: item.id, name: item.name, tags } as Item104);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf105(value: number): Kind105 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store105<T extends Item105 = Item105> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level105 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score105(item), level: Level105.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 105: no item ${id}; ${new Store104().describe(defaults104.id)}`;
    }
    return `${item.name} (${kindOf105(score105(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults105: Readonly<Item105> = { id: 105, name: "m105", tags: ["a", "b"] };
