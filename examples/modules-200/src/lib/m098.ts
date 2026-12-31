import { score097, type Item097 } from "./m097";

/** The records of module 98. */
export interface Item098 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind098 = "small" | "medium" | "large";

enum Level098 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score098(item: Item098): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score097({ id: item.id, name: item.name, tags } as Item097);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf098(value: number): Kind098 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store098<T extends Item098 = Item098> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level098 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score098(item), level: Level098.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 98: no item ${id}`;
    }
    return `${item.name} (${kindOf098(score098(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults098: Readonly<Item098> = { id: 98, name: "m098", tags: ["a", "b"] };
