// An element past the end of every tuple of a union.
declare const either: [number] | [number, string];
declare const open: [number] | [number, ...string[]];
export const [first, second, third] = either;
export const read = either[1];
export const past = either[2];
export const rest = open[5];
