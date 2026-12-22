// A union with a type parameter of its own: the other members infer first, and the parameter takes what is left.
type Item = { value: string };
declare function holds<T>(value: T | { data: T }): value is { data: T };
function isPlain<T>(value: T | { data: T }): value is T {
  return !holds(value);
}
function held(value: Item[] | { data: Item[] }): Item[] {
  return holds(value) ? value.data : value;
}
function plain(value: Item[] | { data: Item[] }): Item[] {
  return isPlain(value) ? value : value.data;
}
declare function either<T>(value: T | { data: T }): T;
declare const mixed: number | { data: number };
const onlyData: string = either({ data: 1 });
const both: string = either(mixed);
declare function listed<T>(value: T | T[]): T;
declare const some: string | string[];
const element: number = listed(some);
const inner: number = listed(["a"]);
declare function called<T>(value: T | (() => T)): T;
const result: number = called(() => "a");
const direct: string = called(1);
declare function optional<T>(value: T | undefined): T;
const kept: string = optional<number>(undefined);
export { held, plain, onlyData, both, element, inner, result, direct, kept };
