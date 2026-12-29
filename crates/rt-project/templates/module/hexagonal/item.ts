/** A thing that the module keeps. */
export interface Item {
  readonly id: string;
  readonly name: string;
}

/** An item with this name, without the spaces around it; nothing when the name is empty. */
export function createItem(id: string, name: string): Item | undefined {
  const trimmed = name.trim();
  return trimmed === "" ? undefined : { id, name: trimmed };
}
