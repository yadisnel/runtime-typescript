// The properties of an object that have a number as their name are the elements of an `ArrayLike`.
export const letters: 1 = Array.from({ length: 2, 0: "a", 1: "b" }, (text) => text);
export const untold: 1 = Array.from({ length: 2 }, (text) => text);
export const mixed: 1 = Array.from({ length: 2, 0: 1, 1: "b" });
export const bytes: Uint8Array = Uint8Array.from({ length: 2, 0: "a" }, (text) => text.length + text.nope);
