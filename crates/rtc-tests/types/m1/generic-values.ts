// A generic function given where a function is expected takes its type arguments from the parameters expected of it.
function same<T>(value: T): T { return value; }
function second<A, B>(first: A, other: B): B { return other; }
function listed<T>(value: T): T[] { return [value]; }
function named<T extends { name: string }>(value: T): T { return value; }
function mapped<T, U>(values: readonly T[], change: (value: T) => U): U[] { return values.map(change); }
function before<T, U>(change: (value: T) => U, values: readonly T[]): U[] { return values.map(change); }
export const numbers: number[] = [1, 2].map(same);
export const wrong: string[] = [1, 2].map(same);
export const places: number[] = ["a", "b"].map(second);
export const wrongPlaces: string[] = ["a", "b"].map(second);
export const nested: boolean[][] = mapped([true], listed);
export const wrongNested: boolean[] = mapped([true], listed);
export const early: string[] = before(same, ["a"]);
export const wrongEarly: number[] = before(same, ["a"]);
export const people: { name: string; age: number }[] = mapped([{ name: "a", age: 1 }], named);
export const nameless = mapped([1], named);
function twice<T>(values: readonly T[]): T[] { return mapped(mapped(values, same), same); }
export const again: number[] = twice([1]);
export const wrongAgain: string[] = twice([1]);
declare const maybe: string[] | undefined;
export const joined: string = maybe?.map(same).join(" ") ?? "none";
export const kept: (value: number) => number = same;
export const wrongKept: (value: number) => string = same;
declare function run<T>(make: (seed: number) => T): T;
export const made: number[] = run(listed);
export const wrongMade: string[] = run(listed);
export const parsed: number[] = ["1.5"].map(parseFloat);
class Box<T> { constructor(public value: T) {} change<U>(by: (value: T) => U): Box<U> { return new Box(by(this.value)); } }
export const boxed: number[] = new Box(1).change(listed).change(same).value;
export const wrongBoxed: string[] = new Box(1).change(listed).change(same).value;
export const reduced: number = [1, 2].reduce(second);
// Composed, they make a generic function.
declare function pipe<A, B, C>(first: (a: A) => B, next: (b: B) => C): (a: A) => C;
export const composed = pipe(listed, same);
export const texts: string[] = composed("a");
export const wrongTexts: number[] = composed("a");
export const lengths = pipe(listed, (all) => all.length);
export const long: number = lengths("a");
export const fromNumber = pipe((n: number) => n, listed);
export const wrongFrom: string[] = fromNumber(1);
