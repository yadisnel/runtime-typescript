import { createItem, type Item } from "../domain/item";

/** Where the items are kept. The infrastructure implements it. */
export interface ItemStore {
  find(id: string): Item | undefined;
  save(item: Item): void;
}

/** Keeps a new item; nothing is kept when its name is empty. */
export function addItem(store: ItemStore, id: string, name: string): Item | undefined {
  const item = createItem(id, name);
  if (item !== undefined) {
    store.save(item);
  }
  return item;
}
