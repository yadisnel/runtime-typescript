import { addItem, type ItemStore } from "./application/items";
import { MemoryItemStore } from "./infrastructure/memory-item-store";

/** A store with one item for each name, whose ids are 1, 2 and so on. */
export function storeWith(...names: string[]): ItemStore {
  const store = new MemoryItemStore();
  for (const [index, name] of names.entries()) {
    addItem(store, String(index + 1), name);
  }
  return store;
}
