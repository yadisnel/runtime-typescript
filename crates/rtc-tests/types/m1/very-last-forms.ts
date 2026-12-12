declare function settings(): { enabled: boolean | undefined };
if (settings().enabled) {
  const on: boolean | undefined = settings().enabled;
}
function widest<T>(first: T, second: T): T {
  return first ?? second;
}
const wide: { a: number; b: string } = widest({ a: 1, b: "x" }, { a: 2 });
declare const maybe: number | null;
const sure: string = maybe!;
function defaults({ a } = { a: 1 }): string {
  return a;
}
[undeclared] = [1];
type FromMissing = Missing extends Array<infer U> ? U : never;
export { wide, sure, defaults };
export type { FromMissing };
