// The last parameters of a function may be left out when they take `void`, in a call and in the type it is given to.
declare function taking(value: void | number): void;
declare function second(first: number, value: void): void;
declare function before(first: void, value: number): void;
declare function maybe(value: number | undefined): void;
declare function anything(value: unknown): void;
export const done: () => void = taking;
export const one: (first: number) => void = second;
export const none: () => void = second;
export const later: () => void = before;
export const undefinedIsAsked: () => void = maybe;
export const unknownIsAsked: () => void = anything;
export const waits: Promise<void> = new Promise<void>((resolve) => {
  const enough: () => void = resolve;
  enough();
});
export const number: Promise<number> = new Promise<number>((resolve) => {
  const enough: () => void = resolve;
  enough();
});
