import { score068, type Item068 } from "./m068";
import { score135, type Item135 } from "./m135";
import { score148, type Item148, Store148, defaults148 } from "./m148";

/** The records of module 149. */
export interface Item149 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

type Kind149 = "small" | "medium" | "large";

enum Level149 {
  Low = 1,
  Mid = 2,
  High = 3,
}

export function score149(item: Item149): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  if (item.tags.length === 0) return total;
  // The modules before this one see a tag less each time, so that the calls end soon.
  const tags = item.tags.slice(1);
  total += score068({ id: item.id, name: item.name, tags } as Item068);
  total += score135({ id: item.id, name: item.name, tags } as Item135);
  total += score148({ id: item.id, name: item.name, tags } as Item148);
  return item.weight === undefined ? total : total * item.weight;
}

function kindOf149(value: number): Kind149 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store149<T extends Item149 = Item149> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level149 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score149(item), level: Level149.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 149: no item ${id}; ${new Store148().describe(defaults148.id)}`;
    }
    return `${item.name} (${kindOf149(score149(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults149: Readonly<Item149> = { id: 149, name: "m149", tags: ["a", "b"] };
