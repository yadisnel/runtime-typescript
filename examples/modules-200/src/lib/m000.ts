
/** The records of module 0. */
export interface Item000 {
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}

export type Kind000 = "small" | "medium" | "large";

export enum Level000 { Low = 1, Mid = 2, High = 3 }

export function score000(item: Item000): number {
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {
    total += tag.charCodeAt(0) % 7;
  }
  return item.weight === undefined ? total : total * item.weight;
}

export function kindOf000(value: number): Kind000 {
  if (value < 10) return "small";
  return value < 100 ? "medium" : "large";
}

export class Store000<T extends Item000 = Item000> {
  #items = new Map<number, T>();

  add(item: T): void {
    this.#items.set(item.id, item);
  }

  find(id: number): T | undefined {
    return this.#items.get(id);
  }

  ranked(): Array<{ item: T; score: number; level: Level000 }> {
    return [...this.#items.values()]
      .map((item) => ({ item, score: score000(item), level: Level000.Mid }))
      .sort((a, b) => b.score - a.score);
  }

  describe(id: number): string {
    const item = this.find(id);
    if (!item) {
      return `module 0: no item ${id}`;
    }
    return `${item.name} (${kindOf000(score000(item))}) [${item.tags.join(", ")}]`;
  }
}

export const defaults000: Readonly<Item000> = { id: 0, name: "m000", tags: ["a", "b"] };

