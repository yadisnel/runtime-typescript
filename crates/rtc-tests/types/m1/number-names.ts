// A name that is the text of a number names a place: the index signature by number takes it, as it takes the number.
interface First {
  0: string;
}
interface Pair {
  0: number;
  1: string;
}
declare const places: ArrayLike<string>;
declare const names: string[];
declare const pair: [number, string];
declare const maybe: [number, string?];
declare const many: [number, ...string[]];

export const read: string = places["1"];
export const one: string | undefined = places["1"];
export const padded = places["01"];
places["1"] = "a";

export function start({ 0: head, length }: ArrayLike<string>): string {
  return `${head.length} ${length}`;
}
export function quoted({ "1": second }: ArrayLike<number>): number {
  return second;
}

export const first: First = ["a"];
export const wrong: First = [1];
export const none: First = [];
export const longer: First = ["a", "b"];
export const two: Pair = [1, "a"];
export const swapped: Pair = ["a", 1];
export const fromList: First = names;
export const fromPair: Pair = pair;
export const fromMaybe: Pair = maybe;
export const fromMany: Pair = many;
