// An assertion of an array literal, whose object literals may only have properties the type knows.
type Item = { id: number };
export const wrong = [{ name: "a" }] as Item[];
export const more = [{ id: 1, name: "a" }] as Item[];
export const last = [{ name: 1 }, { size: 1 }] as Item[];
export const nested = [{ item: { name: 1 } }] as { item: Item }[];
export const deep = [[{ name: 1 }]] as Item[][];
export const inside = { items: [{ name: 1 }] } as { items: Item[] };
export const tuple = [{ name: 1 }] as [Item];
export const either = [{ name: 1 }] as (Item | { size: number })[];
export const other = [{ id: "a" }] as Item[]; // Not a property too many: another type.
export const alone = { id: 1, name: "a" } as Item;
export const unlike = { item: { name: 1 } } as { item: Item };
export const words = [["a"]] as Item[][];
