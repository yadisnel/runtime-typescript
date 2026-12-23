// A mapped type over the keys of a type parameter gives a list for a list, and each member of a union apart.
type Mutable<T> = { -readonly [P in keyof T]: T[P] };
type Maybe<T> = { [P in keyof T]?: T[P] };
type Boxed<T> = { [P in keyof T]: { value: T[P] } };
type All<T> = { -readonly [P in keyof T]-?: T[P] };
declare function boxed<T>(value: T): Boxed<T>;
declare function unboxed<T>(value: T): { -readonly [P in keyof T]: T[P] };
declare const point: { readonly x: number; y?: string };
declare const list: readonly number[];
declare const pair: readonly [number, string?];
declare const open: [number, ...string[]];

const object: { readonly x: { value: number } } = boxed(point);
const wrongObject: { readonly x: { value: string } } = boxed(point);
const items: readonly { value: number }[] = boxed(list);
const wrongItems: { value: number }[] = boxed(list);
const rest: [{ value: number }, ...{ value: string }[]] = boxed(open);
const wrongRest: [{ value: number }, ...{ value: number }[]] = boxed(open);
const primitive: number = boxed(1);
const either: readonly { value: number }[] | { x: { value: number } } = boxed(Math.random() > 0.5 ? point : list);
const wrongEither: readonly { value: number }[] = boxed(Math.random() > 0.5 ? point : list);

const written: Mutable<typeof pair> = [1];
const wrongWritten: Mutable<typeof pair> = ["a"];
const maybe: Maybe<[number, string]> = [];
const all: All<typeof pair> = [1, "a"];
const wrongAll: All<typeof pair> = [1];
const changed = unboxed(pair);
changed[0] = 2;
const whole: All<typeof point> = { x: 1, y: "a" };
whole.x = 2;
const wrongWhole: All<typeof point> = { x: 1 };

export function inside<T extends readonly unknown[]>(value: T): Boxed<T> {
  const made = boxed(value);
  const first = made[0];
  if (first !== undefined) {
    const wrong: string = first;
    return wrong.length > 0 ? made : made;
  }
  return made;
}

type Third = [number, ...string[]][2];
const third: Third = "a";
const wrongThird: Third = 1;

export { object, wrongObject, items, wrongItems, rest, wrongRest, primitive, either, wrongEither, written };
export { wrongWritten, maybe, all, wrongAll, whole, wrongWhole, third, wrongThird };
