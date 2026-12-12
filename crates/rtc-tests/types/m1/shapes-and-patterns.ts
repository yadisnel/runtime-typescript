type Deep = { a: { b: { c: { d: { e: { f: { g: { h: { i: { j: number } } } } } } } } } };
declare const deep: Deep;
const deepText: string = deep;
declare const lists: readonly number[] | readonly string[];
const listText: string = lists;
declare const callback: ((first: number, second?: string, ...rest: boolean[]) => void) | undefined;
const callbackText: string = callback;
function* numbers(): Generator<number, void, unknown> {
  yield 1;
  yield* ["two"];
}
function* delegated() {
  const inner: string = yield* numbers();
}
type Event = { kind: "click"; x: number } | { kind: "key"; code: string };
const extra = { x: 1 };
const clicked: Event = { ...extra, kind: "click" };
const keyed: Event = {
  kind: "key",
  get code(): string {
    return "a";
  },
};
const unknownKind: Event = { kind: "scroll", x: 1 };
function flags(value: boolean): number {
  switch (value) {
    case true:
      return 1;
    case false:
      return 0;
  }
}
declare const notIterable: { length: number };
const [firstItem] = notIterable;
declare const point: { x: number };
const { y } = point;
const { x = "none" } = point;
export { deepText, listText, callbackText, numbers, delegated, clicked, keyed, unknownKind, flags, firstItem, y, x };
