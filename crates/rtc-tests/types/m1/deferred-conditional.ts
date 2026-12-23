// A conditional type over a type parameter waits for it: it is worked out once the parameter is known, and until then
// only itself, or what both its branches take, fits it.
type Ok<T> = { ok: true; value: T };
type Err<E> = { ok: false; error: E };
type Outcome<T, E> = Ok<T> | Err<E>;
type Value<R> = R extends Ok<infer T> ? T : never;
type Failure<R> = R extends Err<infer E> ? E : never;
type Name<T> = T extends string ? "text" : "other";

const value: Value<Outcome<number, string>> = 1;
const failure: Failure<Outcome<number, string>> = 1;
const both: Name<string | number> = "text";
const none: Name<string> = "other";

function named<T>(given: T): Name<T> {
  given;
  return "text";
}
function kept<T>(name: Name<T>): Name<T> {
  return name;
}
function crossed<T, U>(name: Name<T>): Name<U> {
  return name;
}
function read<T>(name: Name<T>): string {
  return name;
}
function misread<T>(name: Name<T>): number {
  return name;
}
const text: "text" = kept<string>("text");
const other: "text" = kept<number>("other");
export const all = [value, failure, both, none, named(1), crossed("other"), read("other"), misread("other"), text, other];
