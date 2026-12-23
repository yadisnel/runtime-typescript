// The values and the errors of a list of outcomes, each in its place, as `Result.all` gives them.
interface Good<T> {
  readonly ok: true;
  readonly value: T;
}
interface Bad<E> {
  readonly ok: false;
  readonly error: E;
}
type Outcome<T, E> = Good<T> | Bad<E>;
type Values<T extends readonly Outcome<unknown, unknown>[]> = {
  -readonly [K in keyof T]: T[K] extends Outcome<infer V, unknown> ? V : never;
};
type Errors<T extends readonly Outcome<unknown, unknown>[]> = T[number] extends Outcome<unknown, infer E> ? E : never;

declare function join<const T extends readonly Outcome<unknown, unknown>[]>(of: T): Outcome<Values<T>, Errors<T>>;
declare const count: Outcome<number, "none">;
declare const name: Outcome<string, "empty">;

const joined = join([count, name]);
if (joined.ok) {
  const [size, text] = joined.value;
  const a: number = size;
  const b: string = text;
  const c: string = size;
  a;
  b;
  c;
} else {
  const why: "none" | "empty" = joined.error;
  const less: "none" = joined.error;
  why;
  less;
}
const listed: Outcome<number, string>[] = [];
const all = join(listed);
export const sum: number = all.ok ? all.value.length : 0;
export const lost: string = all.ok ? all.value.length : "";
