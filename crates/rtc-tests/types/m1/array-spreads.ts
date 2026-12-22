// A spread in an array literal gives its elements, each of which must fit the element of the expected type.
declare const list: number[];
declare const set: Set<number>;
declare const each: Iterable<string>;
const all: number[] = [...list, 1, ...set];
const wrong: string[] = [...list];
const mixed: (string | number)[] = [...each, ...set];
const bad: number[] = [1, ...each];
type Kind = "a" | "b";
declare const kinds: Kind[];
const kept: Kind[] = ["a", ...kinds];
const handlers: ((n: number) => number)[] = [(n) => n, ...[(n: number) => n]];
function gather(errors: Iterable<{ id: number }>): { id: number }[] {
  return [...errors, { id: 1 }];
}
export { all, wrong, mixed, bad, kept, handlers, gather };
