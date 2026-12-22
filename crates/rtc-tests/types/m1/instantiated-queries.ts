// The type of a generic function with its type arguments in place.
declare function pair<A extends string, B = number>(a: A, b: B): { a: A; b: B };
declare function plain(a: string): number;
type One = ReturnType<typeof pair<"x">>;
const one: One = { a: "x", b: 1 };
const other: One = { a: "y", b: 1 };
type Two = typeof pair<"x", boolean>;
declare const two: Two;
two("x", true); two("x", 1);
type Broken = typeof pair<number>;
type Many = typeof pair<"x", 1, 2>;
type None = typeof plain<string>;
type Result = ReturnType<typeof pair<"x", 1, 2>>;
declare const uses: [Broken, Many, None, Result];
export { one, other, uses };
