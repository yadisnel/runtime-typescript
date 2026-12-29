import type { ItemStore } from "../application/items";
import type { Item } from "../domain/item";

/** Keeps the items in memory, for as long as the program runs. */
export class MemoryItemStore implements ItemStore {
  readonly #items = new Map<string, Item>();

  find(id: string): Item | undefined {
    return this.#items.get(id);
  }

  save(item: Item): void {
    this.#items.set(item.id, item);
  }
}
